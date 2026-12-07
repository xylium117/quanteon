//! # Qalibrate — Model Calibration, Inference & Diagnostics Engine
//!
//! `qalibrate` is Quanteon's production-grade library for calibrating quantitative
//! financial models via Maximum Likelihood Estimation (MLE), Bayesian inference,
//! moment matching, and option/yield-curve surface fitting.
//!
//! ## Architecture & Modules
//!
//! - [`problem`]: Core problem formulation traits ([`CalibrationProblem`],
//!   [`CalibrationModel`], [`LikelihoodModel`], [`MomentModel`], [`PricingModel`],
//!   [`CharacteristicFunctionModel`], [`ConditionalVarianceModel`], [`SimulationModel`])
//!   and market observation containers ([`OptionObservation`], [`YieldObservation`]).
//! - [`parameters`]: Typed [`Parameter`], [`ParameterSpace`], [`ParameterBounds`],
//!   [`ParameterConstraint`], [`ParameterTransform`], and [`PriorSpec`] definitions.
//! - [`estimators`]: Statistical estimators including [`MLEEstimator`] (`feature = "mle"`)
//!   and [`BayesianEstimator`] / [`BayesianSampler`] (`feature = "bayesian"`).
//! - [`optimization`]: Global and local numerical optimizers configured via
//!   [`OptimizationConfig`] and [`SolverKind`].
//! - [`models`]: Built-in stochastic volatility, term-structure, and econometric models.
//! - [`diagnostics`]: Convergence checks, residual analysis, and [`DiagnosticReport`]
//!   generation.
//! - [`results`]: Serializable [`CalibrationResult`], [`ParameterEstimate`],
//!   [`ConfidenceInterval`], [`InformationCriteriaSummary`], and [`PosteriorSummary`].
//! - [`integrations`]: Optional adapters for downstream Quanteon crates (e.g., `qallocation`).
//! - [`error`]: Structured [`QalibrateError`] hierarchy and [`Result`] alias.
//!
//! ## Feature Flags
//!
//! - `mle` — Enables [`MLEEstimator`] and likelihood-based information criteria.
//! - `bayesian` — Enables [`BayesianEstimator`] and MCMC [`BayesianSampler`].
//! - `qallocation` — Enables integration helpers with `qallocation`.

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
