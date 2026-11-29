//! Error types for probability distributions.
//!
//! This module provides comprehensive error types for distribution operations,
//! including parameter validation, fitting, and numerical computation errors.

use thiserror::Error;

/// Errors that can occur during parameter validation.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum ParameterError {
    /// Parameter value is outside the valid range.
    #[error("parameter '{name}' must be {constraint}, got {value}")]
    OutOfBounds {
        /// Name of the parameter.
        name: &'static str,
        /// Description of the constraint (e.g., "> 0", "in (0, 1)").
        constraint: &'static str,
        /// The invalid value provided.
        value: f64,
    },

    /// Multiple parameters are invalid.
    #[error("multiple parameter errors: {message}")]
    Multiple {
        /// Combined error message for all invalid parameters
        message: String,
    },

    /// Parameter combination is invalid (e.g., a > b for Uniform(a, b)).
    #[error("invalid parameter combination: {message}")]
    InvalidCombination {
        /// Description of the invalid combination.
        message: String,
    },

    /// Parameter is NaN or infinite.
    #[error("parameter '{name}' must be finite, got {value}")]
    NotFinite {
        /// Name of the parameter.
        name: &'static str,
        /// The invalid value provided.
        value: f64,
    },

    /// Parameter must be an integer but was not.
    #[error("parameter '{name}' must be an integer, got {value}")]
    NotInteger {
        /// Name of the parameter.
        name: &'static str,
        /// The invalid value provided.
        value: f64,
    },

    /// Sample size too small for fitting.
    #[error("insufficient data: need at least {min} samples, got {actual}")]
    InsufficientData {
        /// Minimum required samples.
        min: usize,
        /// Actual samples provided.
        actual: usize,
    },

    /// Data contains values outside the distribution's support.
    #[error("data contains values outside distribution support: {message}")]
    UnsupportedData {
        /// Description of the unsupported data.
        message: String,
    },
}

/// Result type for parameter validation.
pub type ParameterResult<T> = Result<T, ParameterError>;

/// Errors that can occur during distribution fitting (MLE, method of moments, etc.).
#[derive(Error, Debug, Clone, PartialEq)]
pub enum FitError {
    /// Parameter validation failed during fitting.
    #[error("parameter validation failed: {0}")]
    ParameterError(#[from] ParameterError),

    /// Optimization failed to converge within the maximum iterations.
    #[error("fitting did not converge after {iterations} iterations (tolerance: {tolerance})")]
    NotConverged {
        /// Number of iterations performed.
        iterations: usize,
        /// Convergence tolerance used.
        tolerance: f64,
    },

    /// The likelihood function is flat or ill-conditioned.
    #[error("singular or ill-conditioned likelihood: {message}")]
    SingularLikelihood {
        /// Description of the singularity issue.
        message: String,
    },

    /// Numerical error during optimization (e.g., NaN, overflow).
    #[error("numerical error during fitting: {message}")]
    NumericalError {
        /// Description of the numerical issue.
        message: String,
    },

    /// The distribution does not support fitting from data.
    #[error("fitting not supported for this distribution")]
    NotSupported,

    /// Data contains invalid values (NaN, infinity).
    #[error("invalid data: {message}")]
    InvalidData {
        /// Description of the invalid data.
        message: String,
    },

    /// Initial guess for parameters was invalid.
    #[error("invalid initial guess: {message}")]
    InvalidInitialGuess {
        /// Description of the invalid initial guess.
        message: String,
    },
}

/// Result type for fitting operations.
pub type FitResult<T> = Result<T, FitError>;

/// General errors for distribution operations.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum DistributionError {
    /// Parameter validation failed.
    #[error("invalid parameters: {0}")]
    ParameterError(#[from] ParameterError),

    /// Fitting operation failed.
    #[error("fitting failed: {0}")]
    FitError(#[from] FitError),

    /// Sampling failed (e.g., RNG error).
    #[error("sampling failed: {message}")]
    SamplingError {
        /// Description of the sampling failure.
        message: String,
    },

    /// Numerical computation failed (e.g., CDF/quantile computation).
    #[error("numerical error: {message}")]
    NumericalError {
        /// Description of the numerical issue.
        message: String,
    },

    /// The requested operation is not supported for this distribution.
    #[error("operation not supported: {operation}")]
    NotSupported {
        /// Name of the unsupported operation.
        operation: &'static str,
    },

    /// Invalid input value (e.g., quantile outside [0, 1]).
    #[error("invalid input: {message}")]
    InvalidInput {
        /// Description of the invalid input.
        message: String,
    },

    /// Serialization/deserialization error.
    #[error("serialization error: {message}")]
    SerializationError {
        /// Description of the serialization issue.
        message: String,
    },
}

/// Result type for general distribution operations.
pub type DistributionResult<T> = Result<T, DistributionError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parameter_error_display() {
        let err = ParameterError::OutOfBounds {
            name: "sigma",
            constraint: "> 0",
            value: -1.0,
        };
        assert_eq!(err.to_string(), "parameter 'sigma' must be > 0, got -1");
    }

    #[test]
    fn test_fit_error_from_parameter_error() {
        let param_err = ParameterError::OutOfBounds {
            name: "sigma",
            constraint: "> 0",
            value: -1.0,
        };
        let fit_err: FitError = param_err.into();
        assert!(matches!(fit_err, FitError::ParameterError(_)));
    }

    #[test]
    fn test_distribution_error_from_fit_error() {
        let fit_err = FitError::NotConverged {
            iterations: 1000,
            tolerance: 1e-8,
        };
        let dist_err: DistributionError = fit_err.into();
        assert!(matches!(dist_err, DistributionError::FitError(_)));
    }
}
