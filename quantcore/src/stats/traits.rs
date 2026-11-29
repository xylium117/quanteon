//! Shared traits for statistical operations.
//!
//! This module defines core traits that provide a unified interface for
//! statistical computations across the library.

use crate::stats::errors::{StatisticalError, StatsResult};

/// Trait for types that can compute descriptive statistics.
pub trait DescriptiveStats {
    /// Compute the sample mean.
    fn mean(&self) -> Option<f64>;

    /// Compute the sample variance (with Bessel's correction).
    fn variance(&self) -> Option<f64>;

    /// Compute the sample standard deviation.
    fn std_dev(&self) -> Option<f64> {
        self.variance().map(|v| v.sqrt())
    }

    /// Compute the sample skewness.
    fn skewness(&self) -> Option<f64>;

    /// Compute the sample excess kurtosis.
    fn kurtosis(&self) -> Option<f64>;

    /// Compute the minimum value.
    fn min(&self) -> Option<f64>;

    /// Compute the maximum value.
    fn max(&self) -> Option<f64>;

    /// Compute the median (50th percentile).
    fn median(&self) -> Option<f64>;

    /// Compute a specific quantile.
    fn quantile(&self, p: f64) -> Option<f64>;

    /// Compute multiple quantiles at once.
    fn quantiles(&self, probs: &[f64]) -> Vec<Option<f64>> {
        probs.iter().map(|&p| self.quantile(p)).collect()
    }

    /// Number of observations.
    fn count(&self) -> usize;

    /// Check if the data is empty.
    fn is_empty(&self) -> bool {
        self.count() == 0
    }
}

/// Trait for computing confidence intervals.
pub trait ConfidenceIntervalEstimator {
    /// The type of confidence interval returned.
    type Interval;

    /// Compute a confidence interval for the given confidence level.
    ///
    /// # Arguments
    /// * `confidence` - Confidence level in (0, 1), e.g., 0.95 for 95% CI
    ///
    /// # Errors
    /// Returns `StatisticalError::InvalidConfidenceLevel` if confidence is not in (0, 1).
    /// Returns `StatisticalError::InsufficientSamples` if there are too few samples.
    fn confidence_interval(&self, confidence: f64) -> StatsResult<Self::Interval>;

    /// Compute a two-sided confidence interval.
    /// Default implementation assumes Interval has `lower` and `upper` fields.
    fn two_sided_ci(&self, confidence: f64) -> StatsResult<(f64, f64)>
    where
        Self::Interval: ConfidenceIntervalBounds,
    {
        self.confidence_interval(confidence)
            .map(|ci| (ci.lower(), ci.upper()))
    }
}

/// Trait for confidence interval types that have lower and upper bounds.
pub trait ConfidenceIntervalBounds {
    /// Get the lower bound of the confidence interval.
    fn lower(&self) -> f64;
    /// Get the upper bound of the confidence interval.
    fn upper(&self) -> f64;
}

/// Trait for hypothesis testing.
pub trait HypothesisTest {
    /// The test result type.
    type Result;

    /// Perform the hypothesis test.
    ///
    /// # Errors
    /// Returns `StatisticalError` if the test cannot be performed (e.g., insufficient data).
    fn test(&self) -> StatsResult<Self::Result>;

    /// Get the p-value of the test.
    fn p_value(&self) -> Option<f64>;

    /// Get the test statistic.
    fn statistic(&self) -> Option<f64>;
}

/// Trait for correlation computation.
pub trait Correlation {
    /// Compute Pearson correlation coefficient.
    fn pearson(&self) -> Option<f64>;

    /// Compute Spearman rank correlation coefficient.
    fn spearman(&self) -> Option<f64>;

    /// Compute Kendall's tau correlation coefficient.
    fn kendall_tau(&self) -> Option<f64>;
}

/// Trait for types that can be used as sample data.
pub trait SampleData {
    /// Get the number of samples.
    fn len(&self) -> usize;

    /// Check if empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get an iterator over the samples.
    fn iter(&self) -> Box<dyn Iterator<Item = f64> + '_>;

    /// Get a slice if the data is contiguous.
    fn as_slice(&self) -> Option<&[f64]>;
}

impl SampleData for [f64] {
    fn len(&self) -> usize {
        <[f64]>::len(self)
    }

    fn iter(&self) -> Box<dyn Iterator<Item = f64> + '_> {
        let iter = self.iter().copied();
        Box::new(iter)
    }

    fn as_slice(&self) -> Option<&[f64]> {
        Some(self)
    }
}

impl SampleData for Vec<f64> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn iter(&self) -> Box<dyn Iterator<Item = f64> + '_> {
        // Use fully qualified syntax to call inherent Vec::iter, not the trait method
        let iter = <Vec<f64> as AsRef<[f64]>>::as_ref(self).iter().copied();
        Box::new(iter)
    }

    fn as_slice(&self) -> Option<&[f64]> {
        Some(self.as_slice())
    }
}

impl SampleData for &[f64] {
    fn len(&self) -> usize {
        <[f64]>::len(*self)
    }

    fn iter(&self) -> Box<dyn Iterator<Item = f64> + '_> {
        // self is &&[f64], so we need to dereference once to get &[f64]
        let slice: &[f64] = *self;
        let iter = slice.iter().copied();
        Box::new(iter)
    }

    fn as_slice(&self) -> Option<&[f64]> {
        Some(*self)
    }
}

/// Missing value handling policy.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum MissingPolicy {
    /// Fail if any missing values are encountered.
    #[default]
    Error,
    /// Skip missing values (NaN).
    Skip,
    /// Replace missing values with the mean of non-missing values.
    MeanImpute,
    /// Replace missing values with a specified value.
    Value(f64),
}

// Manual Eq impl since f64 doesn't implement Eq
impl Eq for MissingPolicy {}

/// Validate that two slices have the same length.
pub fn validate_equal_length<T, U>(a: &[T], b: &[U], operation: &'static str) -> StatsResult<()> {
    if a.len() != b.len() {
        return Err(StatisticalError::length_mismatch(
            operation,
            a.len(),
            b.len(),
        ));
    }
    Ok(())
}

/// Validate that a slice is not empty.
pub fn validate_non_empty(slice: &[f64], operation: &'static str) -> StatsResult<()> {
    if slice.is_empty() {
        return Err(StatisticalError::empty_data(operation));
    }
    Ok(())
}

/// Validate that a slice has at least `min` elements.
pub fn validate_min_length(slice: &[f64], min: usize, operation: &'static str) -> StatsResult<()> {
    if slice.len() < min {
        return Err(StatisticalError::insufficient_samples(
            operation,
            min,
            slice.len(),
        ));
    }
    Ok(())
}

/// Validate that all values in a slice are finite.
pub fn validate_finite(slice: &[f64], operation: &'static str) -> StatsResult<()> {
    for &x in slice {
        if !x.is_finite() {
            return Err(StatisticalError::non_finite_input(operation));
        }
    }
    Ok(())
}

/// Validate a confidence level is in (0, 1).
pub fn validate_confidence_level(confidence: f64) -> StatsResult<()> {
    if !(0.0 < confidence && confidence < 1.0) {
        return Err(StatisticalError::invalid_confidence_level(confidence));
    }
    Ok(())
}

/// Validate a probability is in [0, 1].
pub fn validate_probability(p: f64) -> StatsResult<()> {
    if !(0.0 <= p && p <= 1.0) {
        return Err(StatisticalError::invalid_probability(p));
    }
    Ok(())
}

/// Validate degrees of freedom is positive.
pub fn validate_dof(dof: f64) -> StatsResult<()> {
    if dof <= 0.0 {
        return Err(StatisticalError::invalid_dof(dof));
    }
    Ok(())
}

/// Handle missing values according to policy.
pub fn handle_missing(data: &[f64], policy: MissingPolicy) -> StatsResult<Vec<f64>> {
    let has_nan = data.iter().any(|&x| x.is_nan());
    if !has_nan {
        return Ok(data.to_vec());
    }

    match policy {
        MissingPolicy::Error => Err(StatisticalError::non_finite_input("handle_missing")),
        MissingPolicy::Skip => Ok(data.iter().copied().filter(|x| x.is_finite()).collect()),
        MissingPolicy::MeanImpute => {
            let valid: Vec<f64> = data.iter().copied().filter(|x| x.is_finite()).collect();
            if valid.is_empty() {
                return Err(StatisticalError::degenerate_data(
                    "handle_missing",
                    "all values are missing",
                ));
            }
            let mean = valid.iter().sum::<f64>() / valid.len() as f64;
            Ok(data
                .iter()
                .copied()
                .map(|x| if x.is_nan() { mean } else { x })
                .collect())
        }
        MissingPolicy::Value(v) => Ok(data
            .iter()
            .copied()
            .map(|x| if x.is_nan() { v } else { x })
            .collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_equal_length() {
        assert!(validate_equal_length(&[1.0, 2.0], &[3.0, 4.0], "test").is_ok());
        assert!(validate_equal_length(&[1.0], &[3.0, 4.0], "test").is_err());
    }

    #[test]
    fn test_validate_non_empty() {
        assert!(validate_non_empty(&[1.0], "test").is_ok());
        assert!(validate_non_empty(&[], "test").is_err());
    }

    #[test]
    fn test_validate_min_length() {
        assert!(validate_min_length(&[1.0, 2.0], 2, "test").is_ok());
        assert!(validate_min_length(&[1.0], 2, "test").is_err());
    }

    #[test]
    fn test_validate_finite() {
        assert!(validate_finite(&[1.0, 2.0], "test").is_ok());
        assert!(validate_finite(&[1.0, f64::NAN], "test").is_err());
        assert!(validate_finite(&[1.0, f64::INFINITY], "test").is_err());
    }

    #[test]
    fn test_validate_confidence_level() {
        assert!(validate_confidence_level(0.95).is_ok());
        assert!(validate_confidence_level(0.0).is_err());
        assert!(validate_confidence_level(1.0).is_err());
        assert!(validate_confidence_level(1.5).is_err());
        assert!(validate_confidence_level(-0.1).is_err());
    }

    #[test]
    fn test_validate_probability() {
        assert!(validate_probability(0.5).is_ok());
        assert!(validate_probability(0.0).is_ok());
        assert!(validate_probability(1.0).is_ok());
        assert!(validate_probability(-0.1).is_err());
        assert!(validate_probability(1.1).is_err());
    }

    #[test]
    fn test_validate_dof() {
        assert!(validate_dof(1.0).is_ok());
        assert!(validate_dof(10.5).is_ok());
        assert!(validate_dof(0.0).is_err());
        assert!(validate_dof(-1.0).is_err());
    }

    #[test]
    fn test_handle_missing() {
        // No missing values
        assert_eq!(
            handle_missing(&[1.0, 2.0, 3.0], MissingPolicy::Error).unwrap(),
            vec![1.0, 2.0, 3.0]
        );

        // Error on NaN
        assert!(handle_missing(&[1.0, f64::NAN, 3.0], MissingPolicy::Error).is_err());

        // Skip NaN
        assert_eq!(
            handle_missing(&[1.0, f64::NAN, 3.0], MissingPolicy::Skip).unwrap(),
            vec![1.0, 3.0]
        );

        // Mean impute
        let result = handle_missing(&[1.0, f64::NAN, 3.0], MissingPolicy::MeanImpute).unwrap();
        assert!((result[1] - 2.0).abs() < 1e-10);
        assert_eq!(result[0], 1.0);
        assert_eq!(result[2], 3.0);

        // Value impute
        assert_eq!(
            handle_missing(&[1.0, f64::NAN, 3.0], MissingPolicy::Value(0.0)).unwrap(),
            vec![1.0, 0.0, 3.0]
        );
    }

    #[test]
    fn test_missing_policy_all_nan() {
        assert!(handle_missing(&[f64::NAN, f64::NAN], MissingPolicy::MeanImpute).is_err());
        assert!(handle_missing(&[f64::NAN, f64::NAN], MissingPolicy::Skip).is_ok());
        let result = handle_missing(&[f64::NAN, f64::NAN], MissingPolicy::Skip).unwrap();
        assert!(result.is_empty());
    }
}
