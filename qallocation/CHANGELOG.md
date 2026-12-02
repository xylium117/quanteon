# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1] - 2026-12-02

### Changed

- Updated workspace dependency compatibility and verified clean `cargo check` / `cargo test` builds

## [0.1.0] - 2026-12-01

### Added

- **8 Objective Functions** implementing `ObjectiveFunction` trait:
  - `MeanVariance` — Classic Markowitz optimization with configurable risk aversion
  - `CVaR` — Conditional Value-at-Risk minimization with confidence level
  - `MaxDiversification` — Maximum Diversification Ratio (Choueifaty et al.)
  - `Entropy` — Entropy maximization for diversification
  - `MaxSharpe` — Sharpe ratio maximization (with optional target risk constraint)
  - `MinVariance` — Minimum variance portfolio (with optional target return)
  - `MaxReturn` — Maximum return subject to risk budget
  - `RiskParity` — Equal risk contributions with budgeting support

- **Comprehensive Constraint System**:
  - Linear constraints (equality/inequality)
  - Box constraints (min/max weight per asset)
  - Cardinality constraints (max number of assets)
  - Turnover constraints (max portfolio turnover)
  - Sector constraints (max exposure per sector)
  - Factor exposure constraints (factor neutrality/tilts)
  - Transaction cost modeling (linear + quadratic)
  - Group constraints (custom asset groups with limits)
  - Fluent `ConstraintBuilder` API

- **6 Risk Models** implementing `RiskModel` trait:
  - `SampleCov` — Sample covariance matrix
  - `LedoitWolf` — Ledoit-Wolf optimal shrinkage
  - `OAS` — Oracle Approximating Shrinkage
  - `ConstantCorrelation` — Constant correlation structure
  - `FactorModel` — PCA-based factor model
  - `RobustCov` — Minimum Covariance Determinant (MCD)

- **5 Returns Estimators** implementing `ReturnsEstimator` trait:
  - `SampleMean` — Arithmetic mean of historical returns
  - `CAPM` — Capital Asset Pricing Model
  - `FactorModel` — PCA factor model expected returns
  - `BlackLitterman` — Black-Litterman with views (portfolio, expected return, confidence)
  - `Shrinkage` — James-Stein shrinkage estimator

- **4 Solvers** implementing `Solver` trait + `SolverFactory`:
  - `OSQP` — Operator Splitting QP Solver (optional `osqp` feature)
  - `ADMM` — Alternating Direction Method of Multipliers (first-order)
  - `InteriorPoint` — Primal-dual interior point method
  - `GradientDescent` — Projected gradient descent

- **Builder API** — Fluent `PortfolioBuilder` with:
  - Chainable configuration for objective, risk model, returns estimator, constraints, solver
  - `quick()` helper for one-liner optimization
  - Asset management (add/remove, bulk from symbols)

- **Analytics Module** — `PortfolioAnalytics` with:
  - Risk decomposition (marginal, component, percentage contributions)
  - Efficient frontier computation
  - Performance metrics: Sharpe, Sortino, Calmar, Omega, Information Ratio, Treynor, M², Kappa
  - Drawdown analysis (max drawdown, average drawdown, drawdown duration)
  - Diagnostics: condition number, effective rank, concentration (HHI), correlation stats

- **Manual Serde Support** — Custom serialization for nalgebra types:
  - `DVectorSerializable` / `DMatrixSerializable` wrappers
  - Full support for `OptimizationResult`, `ObjectiveConfig`, `BlackLittermanConfig`, etc.

- **Core Types** — Complete type system:
  - `Weights`, `CovarianceMatrix`, `ExpectedReturns`, `ObjectiveConfig`
  - `Constraint`, `ConstraintType`, `ConstraintBuilder`
  - `RiskModelType`, `ReturnsEstimatorType`, `SolverType`
  - `BLView`, `BlackLittermanConfig`, `BlackLittermanResult`
  - `OptimizationResult`, `PortfolioDiagnostics`, `EfficientFrontierPoint`


