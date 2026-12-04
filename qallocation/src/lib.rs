//! QAllocation - Quantitative Portfolio Optimization
//!
//! A comprehensive portfolio optimization framework supporting:
//! - Mean-variance optimization
//! - CVaR (Conditional Value at Risk) optimization
//! - Risk parity
//! - Maximum diversification
//! - Entropy regularization
//! - Black-Litterman model
//! - Hierarchical Risk Parity (HRP)
//! - Custom objectives and constraints
//!
//! # License
//!
//! MIT License - Copyright (c) 2026 Ayushman Sarkar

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
