//! Error types for the computation module.

use thiserror::Error;

/// Result type for computation operations.
pub type ComputeResult<T> = Result<T, ComputeError>;

/// Comprehensive error type for computation operations.
#[derive(Error, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ComputeError {
    /// Invalid configuration provided to a computation method.
    #[error("Invalid configuration: {message}")]
    InvalidConfiguration {
        /// Human-readable error message
        message: String,
    },

    /// Invalid dimensions for arrays, tensors, or parameter vectors.
    #[error("Invalid dimensions: expected {expected}, got {actual}")]
    InvalidDimensions {
        /// Expected dimension specification
        expected: String,
        /// Actual dimension specification
        actual: String,
    },

    /// Invalid parameter value (out of range, NaN, infinite, etc.).
    #[error("Invalid parameter '{parameter}': {reason}")]
    InvalidParameter {
        /// Name of the invalid parameter
        parameter: String,
        /// Reason why the parameter is invalid
        reason: String,
    },

    /// Numerical instability detected during computation.
    #[error("Numerical instability: {message}")]
    NumericalInstability {
        /// Description of the numerical issue
        message: String,
    },

    /// Failure during random sampling or sequence generation.
    #[error("Sampling failure: {message}")]
    SamplingFailure {
        /// Description of the sampling failure
        message: String,
    },

    /// The requested method is not supported for the given problem.
    #[error("Unsupported method: {method} for {context}")]
    UnsupportedMethod {
        /// Name of the unsupported method
        method: String,
        /// Context in which the method was requested
        context: String,
    },

    /// Convergence was not achieved within the maximum iterations.
    #[error("Convergence failed after {iterations} iterations: {message}")]
    ConvergenceFailed {
        /// Number of iterations attempted
        iterations: usize,
        /// Description of why convergence failed
        message: String,
    },

    /// Insufficient samples for the requested computation.
    #[error("Insufficient samples: need at least {minimum}, got {actual}")]
    InsufficientSamples {
        /// Minimum required samples
        minimum: usize,
        /// Actual number of samples provided
        actual: usize,
    },

    /// Dimension mismatch in tensor/array operations.
    #[error("Dimension mismatch: {operation} requires {expected} dimensions, got {actual}")]
    DimensionMismatch {
        /// Name of the operation that failed
        operation: String,
        /// Expected number of dimensions
        expected: usize,
        /// Actual number of dimensions provided
        actual: usize,
    },

    /// Invalid state for the operation (e.g., uninitialized, already consumed).
    #[error("Invalid state: {message}")]
    InvalidState {
        /// Description of the invalid state
        message: String,
    },

    /// Resource exhaustion (memory, time, file handles).
    #[error("Resource exhausted: {resource} ({details})")]
    ResourceExhausted {
        /// Name of the exhausted resource
        resource: String,
        /// Additional details about the exhaustion
        details: String,
    },

    /// Internal error indicating a bug in the library.
    #[error("Internal error: {message}")]
    Internal {
        /// Internal error message
        message: String,
    },
}

impl ComputeError {
    /// Create an InvalidConfiguration error.
    pub fn invalid_configuration(message: impl Into<String>) -> Self {
        Self::InvalidConfiguration {
            message: message.into(),
        }
    }

    /// Create an InvalidDimensions error.
    pub fn invalid_dimensions(expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self::InvalidDimensions {
            expected: expected.into(),
            actual: actual.into(),
        }
    }

    /// Create an InvalidParameter error.
    pub fn invalid_parameter(parameter: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::InvalidParameter {
            parameter: parameter.into(),
            reason: reason.into(),
        }
    }

    /// Create a NumericalInstability error.
    pub fn numerical_instability(message: impl Into<String>) -> Self {
        Self::NumericalInstability {
            message: message.into(),
        }
    }

    /// Create a SamplingFailure error.
    pub fn sampling_failure(message: impl Into<String>) -> Self {
        Self::SamplingFailure {
            message: message.into(),
        }
    }

    /// Create an UnsupportedMethod error.
    pub fn unsupported_method(method: impl Into<String>, context: impl Into<String>) -> Self {
        Self::UnsupportedMethod {
            method: method.into(),
            context: context.into(),
        }
    }

    /// Create a ConvergenceFailed error.
    pub fn convergence_failed(iterations: usize, message: impl Into<String>) -> Self {
        Self::ConvergenceFailed {
            iterations,
            message: message.into(),
        }
    }

    /// Create an InsufficientSamples error.
    pub fn insufficient_samples(minimum: usize, actual: usize) -> Self {
        Self::InsufficientSamples { minimum, actual }
    }

    /// Create a DimensionMismatch error.
    pub fn dimension_mismatch(
        operation: impl Into<String>,
        expected: usize,
        actual: usize,
    ) -> Self {
        Self::DimensionMismatch {
            operation: operation.into(),
            expected,
            actual,
        }
    }

    /// Create an InvalidState error.
    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::InvalidState {
            message: message.into(),
        }
    }

    /// Create a ResourceExhausted error.
    pub fn resource_exhausted(resource: impl Into<String>, details: impl Into<String>) -> Self {
        Self::ResourceExhausted {
            resource: resource.into(),
            details: details.into(),
        }
    }

    /// Create an Internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal {
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_creation() {
        let err = ComputeError::invalid_configuration("test message");
        assert!(matches!(err, ComputeError::InvalidConfiguration { .. }));

        let err = ComputeError::invalid_dimensions("10", "5");
        assert!(matches!(err, ComputeError::InvalidDimensions { .. }));

        let err = ComputeError::invalid_parameter("alpha", "must be positive");
        assert!(matches!(err, ComputeError::InvalidParameter { .. }));
    }

    #[test]
    fn test_error_display() {
        let err = ComputeError::invalid_configuration("bad config");
        assert_eq!(err.to_string(), "Invalid configuration: bad config");

        let err = ComputeError::invalid_parameter("x", "NaN");
        assert_eq!(err.to_string(), "Invalid parameter 'x': NaN");
    }
}
