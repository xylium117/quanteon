//! # QAllocation — Quantitative Portfolio Optimization & Risk Modeling
//!
//! `qallocation` provides a production-grade framework for portfolio construction,
//! covariance estimation, expected-return modeling, and constrained convex/non-convex
//! optimization.
//!
//! ## Architecture & Modules
//!
//! - [`builder`]: Fluent [`PortfolioBuilder`] API and [`quick`] helpers for end-to-end
//!   portfolio construction.
//! - [`objectives`]: Standard and custom [`ObjectiveFunction`] implementations including
//!   Mean-Variance, Conditional Value-at-Risk (CVaR), Risk Parity, Maximum
//!   Diversification, and Entropy Regularization.
//! - [`constraints`]: Declarative [`ConstraintBuilder`] for box bounds, linear equality/
//!   inequality constraints, sector/group limits, and turnover caps.
//! - [`returns`]: Expected return estimators including historical, shrinkage, and the
//!   [`BlackLittermanEstimator`].
//! - [`risk`]: Covariance and factor risk models ([`SampleCovariance`], [`LedoitWolf`],
//!   [`OracleApproximatingShrinkage`], [`RobustCovariance`], [`FactorModelRisk`]).
//! - [`solvers`]: Pluggable optimization backends ([`InteriorPointSolver`], plus
//!   [`OSQPSolver`] and [`ADMMSolver`] when `feature = "osqp"` is enabled).
//! - [`analytics`]: Post-optimization [`PortfolioAnalytics`], [`Diagnostics`], and
//!   performance/risk [`AttributionResult`] reporting.
//! - [`types`]: Canonical configuration, solution, and metric types.
//!
//! ## Feature Flags
//!
//! - `osqp` — Enables the [`OSQPSolver`] and [`ADMMSolver`] quadratic programming backends.
//!
//! ## License
//!
//! MIT OR Apache-2.0 — Copyright (c) 2026 Ayushman Sarkar

// Suppress unused crate dependencies (feature-gated or indirect)
use anyhow as _;
use arc_swap as _;
use chrono as _;
use config as _;
use figment as _;
use indexmap as _;
use metrics as _;
use metrics_exporter_prometheus as _;
use ndarray as _;
use ndarray_linalg as _;
use once_cell as _;
use parking_lot as _;
use qdata as _;
use serde_with as _;
use statrs as _;
use tokio as _;
use tracing as _;
use tracing_subscriber as _;

pub mod analytics;
pub mod builder;
pub mod constraints;
pub mod objectives;
pub mod returns;
pub mod risk;
pub mod solvers;
pub mod types;

pub use analytics::{AttributionResult, DiagnosticReport, Diagnostics, PortfolioAnalytics};
pub use builder::{quick, OptimizationResult, PortfolioBuilder};
pub use constraints::ConstraintBuilder;
pub use objectives::{create_objective, utils, ObjectiveFunction};
pub use returns::{BlackLittermanEstimator, ReturnsEstimator, ReturnsEstimatorFactory};
pub use risk::{
    FactorModelRisk, LedoitWolf, OracleApproximatingShrinkage, RiskModel, RiskModelFactory,
    RobustCovariance, SampleCovariance,
};
#[cfg(feature = "osqp")]
pub use solvers::{ADMMSolver, OSQPSolver};
pub use solvers::{InteriorPointSolver, Solver, SolverFactory};
pub use types::{
    BLView, BlackLittermanConfig, BlackLittermanResult, BoxConstraints, Constraint,
    ConstraintSense, ConstraintType, CovarianceType, ExpectedReturnsConfig, ExpectedReturnsMethod,
    FactorModelResult, LinearConstraint, ObjectiveConfig, ObjectiveDirection, ObjectiveError,
    ObjectiveType, OptimizationSolution, PortfolioMetrics, RiskDecomposition, RiskModelConfig,
    SolverComplexity, SolverConfig, SolverInfo, SolverStatus, Weights,
};
