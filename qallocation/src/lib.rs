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
