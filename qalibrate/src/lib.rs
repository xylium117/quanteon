//! Qalibrate — Quanteon's production-grade model calibration, MLE, Bayesian inference,
//! financial model library, and diagnostics engine.

pub mod diagnostics;
pub mod error;
pub mod estimators;
pub mod integrations;
pub mod models;
pub mod optimization;
pub mod parameters;
pub mod problem;
pub mod results;

pub use diagnostics::{DiagnosticMetric, DiagnosticReport};
pub use error::{
    CalibrationError, ConvergenceError, DiagnosticError, EstimationError, ModelError,
    OptimizationError, ParameterError, QalibrateError, Result,
};
#[cfg(feature = "mle")]
pub use estimators::MLEEstimator;
#[cfg(feature = "bayesian")]
pub use estimators::{BayesianEstimator, BayesianSampler};
pub use optimization::{OptimizationConfig, SolverKind};
pub use parameters::{
    Parameter, ParameterBounds, ParameterConstraint, ParameterSpace, ParameterTransform, PriorSpec,
};
pub use problem::{
    CalibrationData, CalibrationMethod, CalibrationModel, CalibrationObjective, CalibrationOptions,
    CalibrationProblem, CharacteristicFunctionModel, ConditionalVarianceModel, LikelihoodModel,
    MomentModel, OptionObservation, PricingModel, SimulationModel, YieldObservation,
};
pub use results::{
    CalibrationResult, ConfidenceInterval, ConvergenceStatus, DiagnosticNote,
    InformationCriteriaSummary, OptimizationSummary, ParameterEstimate, PosteriorParameterSummary,
    PosteriorSummary, UncertaintyEstimate, RESULT_VERSION,
};

// Suppress unused crate dependencies
#[cfg(feature = "qallocation")]
use qallocation as _;
