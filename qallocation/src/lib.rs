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
//! - [`solvers`]: Pure-Rust optimization backends ([`ADMMSolver`],
//!   [`InteriorPointSolver`], and [`GradientDescentSolver`]).
//! - [`analytics`]: Post-optimization [`PortfolioAnalytics`], [`Diagnostics`], and
//!   performance/risk [`AttributionResult`] reporting.
//! - [`types`]: Canonical configuration, solution, and metric types.
//!
//! ## License
//!
//! MIT — Copyright (c) 2026 Ayushman Sarkar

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
use once_cell as _;
use parking_lot as _;
use qdata as _;
use serde_with as _;
use tokio as _;
use tracing as _;
use tracing_subscriber as _;

pub mod analytics;
pub mod baselines;
pub mod builder;
pub mod constraints;
pub mod deep;
pub mod experimental;
pub mod graph;
pub mod greeks;
pub mod mpc;
pub mod objectives;
pub mod returns;
pub mod risk;
pub mod risk_premia;
pub mod robust;
pub mod solvers;
pub mod types;

pub use analytics::{AttributionResult, DiagnosticReport, Diagnostics, PortfolioAnalytics};
pub use builder::{quick, OptimizationResult, PortfolioBuilder};
pub use constraints::ConstraintBuilder;
pub use deep::{extract_return_features, softmax, DeepPortfolioAllocator, DenseLayer};
pub use graph::{
    correlation_distance_matrix, covariance_to_correlation, graph_centrality_allocation,
    hrp_allocation, seriate_hierarchical,
};
pub use greeks::{
    aggregate_portfolio_greeks, bs_greeks, bs_price, mc_lr_greeks_bs, mc_pathwise_greeks_bs,
    GreeksResult, OptionParams, OptionPosition, PortfolioGreeks,
};
pub use mpc::{MpcConfig, MpcSolution, MpcSolver};
pub use objectives::{create_objective, utils, ObjectiveFunction};
pub use returns::{BlackLittermanEstimator, ReturnsEstimator, ReturnsEstimatorFactory};
pub use risk::{
    FactorModelRisk, LedoitWolf, OracleApproximatingShrinkage, RiskModel, RiskModelFactory,
    RobustCovariance, SampleCovariance,
};
pub use risk_premia::{
    build_factor_covariance, decompose_portfolio_risk, FactorModelSpec, FactorTimingSignal,
    RiskPremiaConfig, RiskPremiaOptimizer, RiskPremiaResult, RiskPremiaStrategy,
};
pub use robust::{project_box_simplex, solve_robust_mean_variance, AmbiguitySet, RobustSolution};
pub use solvers::{ADMMSolver, GradientDescentSolver, InteriorPointSolver, Solver, SolverFactory};
pub use types::{
    BLView, BlackLittermanConfig, BlackLittermanResult, BoxConstraints, Constraint,
    ConstraintSense, ConstraintType, CovarianceType, ExpectedReturnsConfig, ExpectedReturnsMethod,
    FactorModelResult, LinearConstraint, ObjectiveConfig, ObjectiveDirection, ObjectiveError,
    ObjectiveType, OptimizationSolution, PortfolioMetrics, RiskDecomposition, RiskModelConfig,
    SolverComplexity, SolverConfig, SolverInfo, SolverStatus, Weights,
};
