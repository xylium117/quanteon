//! Error types for statistical operations.
//!
//! This module provides comprehensive error types for statistical computations,
//! including hypothesis testing, confidence intervals, correlation, and
//! descriptive statistics.

use thiserror::Error;

/// Result type for statistical operations.
pub type StatsResult<T> = Result<T, StatisticalError>;

/// Comprehensive error type for statistical operations.
#[derive(Error, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum StatisticalError {
    /// Input data is empty.
    #[error("empty data: {operation} requires at least one sample")]
    EmptyData {
        /// Name of the operation that failed.
        operation: &'static str,
    },

    /// Insufficient number of samples for the requested computation.
    #[error("insufficient samples: {operation} requires at least {minimum} samples, got {actual}")]
    InsufficientSamples {
        /// Name of the operation that failed.
        operation: &'static str,
        /// Minimum required samples.
        minimum: usize,
        /// Actual samples provided.
        actual: usize,
    },

    /// Invalid parameter value (out of range, NaN, infinite, etc.).
    #[error("invalid parameter '{parameter}': {reason}")]
    InvalidParameter {
        /// Name of the invalid parameter.
        parameter: &'static str,
        /// Reason for the invalidity.
        reason: String,
    },

    /// Input contains NaN or infinite values.
    #[error("non-finite input: {operation} received NaN or infinite values")]
    NonFiniteInput {
        /// Name of the operation that failed.
        operation: &'static str,
    },

    /// Length mismatch between input arrays.
    #[error("length mismatch: {operation} requires equal-length inputs (got {len1} and {len2})")]
    LengthMismatch {
        /// Name of the operation that failed.
        operation: &'static str,
        /// Length of the first input.
        len1: usize,
        /// Length of the second input.
        len2: usize,
    },

    /// Numerical instability detected during computation.
    #[error("numerical instability in {operation}: {message}")]
    NumericalInstability {
        /// Name of the operation that failed.
        operation: &'static str,
        /// Description of the instability.
        message: String,
    },

    /// Data is degenerate (e.g., zero variance, constant values).
    #[error("degenerate data: {operation} cannot proceed ({message})")]
    DegenerateData {
        /// Name of the operation that failed.
        operation: &'static str,
        /// Description of the degeneracy.
        message: String,
    },

    /// The requested statistical method is not supported.
    #[error("unsupported method: {method} for {context}")]
    UnsupportedMethod {
        /// Name of the unsupported method.
        method: &'static str,
        /// Context where the method was requested.
        context: &'static str,
    },

    /// Confidence level is outside valid range (0, 1).
    #[error("invalid confidence level: must be in (0, 1), got {value}")]
    InvalidConfidenceLevel {
        /// The invalid confidence level value.
        value: f64,
    },

    /// Probability value is outside valid range [0, 1].
    #[error("invalid probability: must be in [0, 1], got {value}")]
    InvalidProbability {
        /// The invalid probability value.
        value: f64,
    },

    /// Degrees of freedom is invalid (must be positive).
    #[error("invalid degrees of freedom: must be positive, got {value}")]
    InvalidDegreesOfFreedom {
        /// The invalid degrees of freedom value.
        value: f64,
    },

    /// Quantile index is out of bounds.
    #[error("quantile index out of bounds: index {index} not in [0, {max}]")]
    QuantileIndexOutOfBounds {
        /// The invalid index.
        index: usize,
        /// Maximum valid index.
        max: usize,
    },

    /// Convergence was not achieved within the maximum iterations.
    #[error("convergence failed after {iterations} iterations: {message}")]
    ConvergenceFailed {
        /// Number of iterations performed.
        iterations: usize,
        /// Additional details about the failure.
        message: String,
    },
}

impl StatisticalError {
    /// Create an EmptyData error.
    pub fn empty_data(operation: &'static str) -> Self {
        Self::EmptyData { operation }
    }

    /// Create an InsufficientSamples error.
    pub fn insufficient_samples(operation: &'static str, minimum: usize, actual: usize) -> Self {
        Self::InsufficientSamples {
            operation,
            minimum,
            actual,
        }
    }

    /// Create an InvalidParameter error.
    pub fn invalid_parameter(parameter: &'static str, reason: impl Into<String>) -> Self {
        Self::InvalidParameter {
            parameter,
            reason: reason.into(),
        }
    }

    /// Create a NonFiniteInput error.
    pub fn non_finite_input(operation: &'static str) -> Self {
        Self::NonFiniteInput { operation }
    }

    /// Create a LengthMismatch error.
    pub fn length_mismatch(operation: &'static str, len1: usize, len2: usize) -> Self {
        Self::LengthMismatch {
            operation,
            len1,
            len2,
        }
    }

    /// Create a NumericalInstability error.
    pub fn numerical_instability(operation: &'static str, message: impl Into<String>) -> Self {
        Self::NumericalInstability {
            operation,
            message: message.into(),
        }
    }

    /// Create a DegenerateData error.
    pub fn degenerate_data(operation: &'static str, message: impl Into<String>) -> Self {
        Self::DegenerateData {
            operation,
            message: message.into(),
        }
    }

    /// Create an UnsupportedMethod error.
    pub fn unsupported_method(method: &'static str, context: &'static str) -> Self {
        Self::UnsupportedMethod { method, context }
    }

    /// Create an InvalidConfidenceLevel error.
    pub fn invalid_confidence_level(value: f64) -> Self {
        Self::InvalidConfidenceLevel { value }
    }

    /// Create an InvalidProbability error.
    pub fn invalid_probability(value: f64) -> Self {
        Self::InvalidProbability { value }
    }

    /// Create an InvalidDegreesOfFreedom error.
    pub fn invalid_dof(value: f64) -> Self {
        Self::InvalidDegreesOfFreedom { value }
    }

    /// Create a QuantileIndexOutOfBounds error.
    pub fn quantile_index_out_of_bounds(index: usize, max: usize) -> Self {
        Self::QuantileIndexOutOfBounds { index, max }
    }

    /// Create a ConvergenceFailed error.
    pub fn convergence_failed(iterations: usize, message: impl Into<String>) -> Self {
        Self::ConvergenceFailed {
            iterations,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_creation() {
        let err = StatisticalError::empty_data("mean");
        assert!(matches!(err, StatisticalError::EmptyData { .. }));

        let err = StatisticalError::insufficient_samples("variance", 2, 1);
        assert!(matches!(err, StatisticalError::InsufficientSamples { .. }));

        let err = StatisticalError::invalid_parameter("alpha", "must be in (0, 1)");
        assert!(matches!(err, StatisticalError::InvalidParameter { .. }));

        let err = StatisticalError::non_finite_input("correlation");
        assert!(matches!(err, StatisticalError::NonFiniteInput { .. }));

        let err = StatisticalError::length_mismatch("correlation", 10, 5);
        assert!(matches!(err, StatisticalError::LengthMismatch { .. }));

        let err = StatisticalError::numerical_instability("quantile", "extreme tail");
        assert!(matches!(err, StatisticalError::NumericalInstability { .. }));

        let err = StatisticalError::degenerate_data("variance", "zero variance");
        assert!(matches!(err, StatisticalError::DegenerateData { .. }));

        let err = StatisticalError::unsupported_method("jackknife", "bootstrap");
        assert!(matches!(err, StatisticalError::UnsupportedMethod { .. }));

        let err = StatisticalError::invalid_confidence_level(1.5);
        assert!(matches!(
            err,
            StatisticalError::InvalidConfidenceLevel { .. }
        ));

        let err = StatisticalError::invalid_probability(-0.1);
        assert!(matches!(err, StatisticalError::InvalidProbability { .. }));

        let err = StatisticalError::invalid_dof(-1.0);
        assert!(matches!(
            err,
            StatisticalError::InvalidDegreesOfFreedom { .. }
        ));

        let err = StatisticalError::quantile_index_out_of_bounds(10, 5);
        assert!(matches!(
            err,
            StatisticalError::QuantileIndexOutOfBounds { .. }
        ));

        let err = StatisticalError::convergence_failed(100, "no convergence");
        assert!(matches!(err, StatisticalError::ConvergenceFailed { .. }));
    }

    #[test]
    fn test_error_display() {
        let err = StatisticalError::empty_data("mean");
        assert_eq!(
            err.to_string(),
            "empty data: mean requires at least one sample"
        );

        let err = StatisticalError::insufficient_samples("variance", 2, 1);
        assert_eq!(
            err.to_string(),
            "insufficient samples: variance requires at least 2 samples, got 1"
        );

        let err = StatisticalError::invalid_parameter("alpha", "must be in (0, 1)");
        assert_eq!(
            err.to_string(),
            "invalid parameter 'alpha': must be in (0, 1)"
        );

        let err = StatisticalError::invalid_confidence_level(1.5);
        assert_eq!(
            err.to_string(),
            "invalid confidence level: must be in (0, 1), got 1.5"
        );

        let err = StatisticalError::invalid_probability(-0.1);
        assert_eq!(
            err.to_string(),
            "invalid probability: must be in [0, 1], got -0.1"
        );
    }
}
