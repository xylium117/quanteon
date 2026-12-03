//! Unified error architecture for Qalibrate.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Unified public error type for Qalibrate.
#[derive(Debug, Error)]
pub enum QalibrateError {
    /// Calibration setup or execution error.
    #[error("Calibration error: {0}")]
    Calibration(#[from] CalibrationError),

    /// Financial or statistical model error.
    #[error("Model error: {0}")]
    Model(#[from] ModelError),

    /// Parameter definition, bounds, or transform error.
    #[error("Parameter error: {0}")]
    Parameter(#[from] ParameterError),

    /// Estimation algorithm error.
    #[error("Estimation error: {0}")]
    Estimation(#[from] EstimationError),

    /// Numerical optimization error.
    #[error("Optimization error: {0}")]
    Optimization(#[from] OptimizationError),

    /// Convergence failure.
    #[error("Convergence error: {0}")]
    Convergence(#[from] ConvergenceError),

    /// Diagnostic computation error.
    #[error("Diagnostic error: {0}")]
    Diagnostic(#[from] DiagnosticError),

    /// Serialization / deserialization error.
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

/// Calibration problem errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum CalibrationError {
    #[error("Invalid calibration data: {0}")]
    InvalidData(String),

    #[error("Unsupported calibration objective: {0}")]
    UnsupportedObjective(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

/// Model errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModelError {
    #[error("Unknown model: {0}")]
    UnknownModel(String),

    #[error("Capability '{capability}' not supported by model '{model}'")]
    UnsupportedCapability { model: String, capability: String },

    #[error("Numerical evaluation failed in '{model}': {reason}")]
    NumericalFailure { model: String, reason: String },
}

/// Parameter validation and transform errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ParameterError {
    #[error("Parameter count mismatch: expected {expected}, found {found}")]
    CountMismatch { expected: usize, found: usize },

    #[error("Unknown parameter '{0}'")]
    UnknownParameter(String),

    #[error("Duplicate parameter name '{0}'")]
    DuplicateParameter(String),

    #[error("Parameter '{name}' value {value} violates bounds [{lower}, {upper}]")]
    OutOfBounds {
        name: String,
        value: String,
        lower: String,
        upper: String,
    },

    #[error("Constraint violated: {0}")]
    ConstraintViolated(String),

    #[error("Non-finite parameter value for '{0}'")]
    NonFinite(String),
}

/// Estimation errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum EstimationError {
    #[error("Invalid objective value: {0}")]
    InvalidObjective(String),

    #[error("Gradient evaluation failed: {0}")]
    GradientFailure(String),

    #[error("Hessian is singular or ill-conditioned: {0}")]
    SingularHessian(String),

    #[error("All {0} multi-start runs failed")]
    AllStartsFailed(usize),

    #[error("MCMC sampling failed: {0}")]
    SamplingFailed(String),
}

/// Numerical optimization errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum OptimizationError {
    #[error("Line search failed to find descent step")]
    LineSearchFailed,

    #[error("Solver '{0}' is not available")]
    UnavailableSolver(String),

    #[error("Numerical failure during optimization: {0}")]
    Numerical(String),
}

/// Convergence errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConvergenceError {
    #[error("Maximum iterations ({0}) reached without convergence")]
    MaxIterations(usize),

    #[error("Divergent transitions detected ({0})")]
    Divergences(usize),
}

/// Diagnostic errors.
#[derive(Debug, Clone, Error, Serialize, Deserialize, PartialEq, Eq)]
pub enum DiagnosticError {
    #[error("Insufficient samples for diagnostic '{0}'")]
    InsufficientSamples(String),

    #[error("Diagnostic '{metric}' unavailable: {reason}")]
    Unavailable { metric: String, reason: String },
}

/// Convenience result alias for Qalibrate.
pub type Result<T> = std::result::Result<T, QalibrateError>;
