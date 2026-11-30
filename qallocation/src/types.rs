//! Core types for portfolio optimization

pub use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

// Serde wrapper for nalgebra matrices - manual impl to avoid version conflicts
#[derive(Debug, Clone)]
pub struct DMatrixSerializable(pub DMatrix<f64>);

impl From<DMatrix<f64>> for DMatrixSerializable {
    fn from(m: DMatrix<f64>) -> Self {
        DMatrixSerializable(m)
    }
}

impl From<DMatrixSerializable> for DMatrix<f64> {
    fn from(m: DMatrixSerializable) -> Self {
        m.0
    }
}

impl std::ops::Deref for DMatrixSerializable {
    type Target = DMatrix<f64>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for DMatrixSerializable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

// Arithmetic operations for DMatrixSerializable
impl std::ops::Mul<f64> for DMatrixSerializable {
    type Output = DMatrix<f64>;
    fn mul(self, rhs: f64) -> Self::Output {
        self.0 * rhs
    }
}

impl std::ops::Mul<f64> for &DMatrixSerializable {
    type Output = DMatrix<f64>;
    fn mul(self, rhs: f64) -> Self::Output {
        &self.0 * rhs
    }
}

impl std::ops::Add for DMatrixSerializable {
    type Output = DMatrix<f64>;
    fn add(self, rhs: Self) -> Self::Output {
        self.0 + rhs.0
    }
}

impl std::ops::Sub for DMatrixSerializable {
    type Output = DMatrix<f64>;
    fn sub(self, rhs: Self) -> Self::Output {
        self.0 - rhs.0
    }
}

impl std::ops::Neg for DMatrixSerializable {
    type Output = DMatrix<f64>;
    fn neg(self) -> Self::Output {
        -self.0
    }
}

// Arithmetic operations for DVectorSerializable
impl std::ops::Mul<f64> for DVectorSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: f64) -> Self::Output {
        self.0 * rhs
    }
}

impl std::ops::Mul<f64> for &DVectorSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: f64) -> Self::Output {
        &self.0 * rhs
    }
}

impl std::ops::Add for DVectorSerializable {
    type Output = DVector<f64>;
    fn add(self, rhs: Self) -> Self::Output {
        self.0 + rhs.0
    }
}

impl std::ops::Sub for DVectorSerializable {
    type Output = DVector<f64>;
    fn sub(self, rhs: Self) -> Self::Output {
        self.0 - rhs.0
    }
}

impl std::ops::Neg for DVectorSerializable {
    type Output = DVector<f64>;
    fn neg(self) -> Self::Output {
        -self.0
    }
}

// Matrix-vector multiplication
impl std::ops::Mul<&DVectorSerializable> for &DMatrixSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: &DVectorSerializable) -> Self::Output {
        &self.0 * &rhs.0
    }
}

impl std::ops::Mul<DVectorSerializable> for DMatrixSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: DVectorSerializable) -> Self::Output {
        self.0 * rhs.0
    }
}

impl std::ops::Mul<&DVectorSerializable> for DMatrixSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: &DVectorSerializable) -> Self::Output {
        self.0 * &rhs.0
    }
}

impl std::ops::Mul<DVectorSerializable> for &DMatrixSerializable {
    type Output = DVector<f64>;
    fn mul(self, rhs: DVectorSerializable) -> Self::Output {
        &self.0 * rhs.0
    }
}

// Manual serde impl to avoid version conflicts with nalgebra
impl serde::Serialize for DMatrixSerializable {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let rows = self.nrows();
        let cols = self.ncols();
        let data: Vec<f64> = self.iter().copied().collect();
        (rows, cols, data).serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for DMatrixSerializable {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (rows, cols, data): (usize, usize, Vec<f64>) =
            serde::Deserialize::deserialize(deserializer)?;
        if data.len() != rows * cols {
            return Err(serde::de::Error::custom("Matrix data length mismatch"));
        }
        Ok(DMatrixSerializable(DMatrix::from_vec(rows, cols, data)))
    }
}

// Serde wrapper for nalgebra vectors - manual impl to avoid version conflicts
#[derive(Debug, Clone)]
pub struct DVectorSerializable(pub DVector<f64>);

impl From<DVector<f64>> for DVectorSerializable {
    fn from(v: DVector<f64>) -> Self {
        DVectorSerializable(v)
    }
}

impl From<DVectorSerializable> for DVector<f64> {
    fn from(v: DVectorSerializable) -> Self {
        v.0
    }
}

impl std::ops::Deref for DVectorSerializable {
    type Target = DVector<f64>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for DVectorSerializable {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

// Manual serde impl to avoid version conflicts with nalgebra
impl serde::Serialize for DVectorSerializable {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let data: Vec<f64> = self.iter().copied().collect();
        data.serialize(serializer)
    }
}

impl<'de> serde::Deserialize<'de> for DVectorSerializable {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let data: Vec<f64> = serde::Deserialize::deserialize(deserializer)?;
        Ok(DVectorSerializable(DVector::from_vec(data)))
    }
}

// Dot product for DVectorSerializable
impl DVectorSerializable {
    pub fn dot(&self, other: &DVectorSerializable) -> f64 {
        self.0.dot(&other.0)
    }

    pub fn dot_raw(&self, other: &DVector<f64>) -> f64 {
        self.0.dot(other)
    }
}

impl<'a> std::ops::Mul<&'a DVectorSerializable> for &'a DVectorSerializable {
    type Output = f64;
    fn mul(self, rhs: &'a DVectorSerializable) -> Self::Output {
        self.0.dot(&rhs.0)
    }
}

/// Objective function errors
#[derive(Debug, Error)]
pub enum ObjectiveError {
    #[error("Computation error: {0}")]
    ComputationError(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Dimension mismatch: {0}")]
    DimensionMismatch(String),
    #[error("Optimization failed: {0}")]
    OptimizationFailed(String),
}

/// Portfolio weights vector
pub type Weights = DVector<f64>;

/// Asset identifiers
pub type AssetId = String;

/// Expected returns vector
pub type ExpectedReturns = DVector<f64>;

/// Covariance matrix (dense)
pub type CovarianceMatrix = DMatrix<f64>;

/// Factor loadings matrix: assets × factors
pub type FactorLoadings = DMatrix<f64>;

/// Factor covariance matrix: factors × factors
pub type FactorCovariance = DMatrix<f64>;

/// Idiosyncratic variance vector (diagonal of D)
pub type IdiosyncraticVariance = DVector<f64>;

/// Serializable versions for public API (avoid nalgebra version conflicts)
pub type SerializableCovarianceMatrix = DMatrixSerializable;
pub type SerializableExpectedReturns = DVectorSerializable;
pub type SerializableWeights = DVectorSerializable;
pub type SerializableFactorLoadings = DMatrixSerializable;
pub type SerializableFactorCovariance = DMatrixSerializable;
pub type SerializableIdiosyncraticVariance = DVectorSerializable;

/// Objective function types supported
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveType {
    MeanVariance,
    CVaR,
    RiskParity,
    MaxDiversification,
    Entropy,
    MaxSharpe,
    MinVariance,
    MaxReturn,
    Custom,
}

/// Configuration for objective functions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectiveConfig {
    pub objective_type: ObjectiveType,
    /// Risk aversion parameter (λ) for mean-variance
    pub risk_aversion: Option<f64>,
    /// Target return for max-sharpe / min-variance
    pub target_return: Option<f64>,
    /// Target risk for max-return
    pub target_risk: Option<f64>,
    /// Confidence level for CVaR (e.g., 0.95)
    pub confidence_level: Option<f64>,
    /// Custom objective parameters
    pub custom_params: Option<HashMap<String, f64>>,
}

impl Default for ObjectiveConfig {
    fn default() -> Self {
        Self {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(1.0),
            target_return: None,
            target_risk: None,
            confidence_level: Some(0.95),
            custom_params: None,
        }
    }
}

/// Constraint types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstraintType {
    LinearEquality,
    LinearInequality,
    Box,
    Cardinality,
    Turnover,
    Sector,
    FactorExposure,
    TransactionCost,
    Group,
    Custom,
}

/// Covariance matrix representation types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CovarianceType {
    Dense,
    Factor,
    Shrinkage,
    LedoitWolf,
    OracleApproximating,
}

/// Risk model configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskModelConfig {
    pub cov_type: CovarianceType,
    /// For factor models: number of factors
    pub num_factors: Option<usize>,
    /// For shrinkage: shrinkage intensity (0-1)
    pub shrinkage_intensity: Option<f64>,
    /// For factor models: factor returns window
    pub factor_window: Option<usize>,
    /// Minimum eigenvalue for regularization
    pub min_eigenvalue: Option<f64>,
    /// Whether to use robust estimation
    pub robust: Option<bool>,
    /// Custom parameters
    pub custom: HashMap<String, serde_json::Value>,
}

impl Default for RiskModelConfig {
    fn default() -> Self {
        Self {
            cov_type: CovarianceType::LedoitWolf,
            num_factors: None,
            shrinkage_intensity: None,
            factor_window: None,
            min_eigenvalue: Some(1e-8),
            robust: Some(false),
            custom: HashMap::new(),
        }
    }
}

/// Expected returns estimation configuration
#[derive(Debug, Clone)]
pub struct ExpectedReturnsConfig {
    /// Estimation method
    pub method: ExpectedReturnsMethod,
    /// For factor models: factor loadings
    pub factor_loadings: Option<FactorLoadings>,
    /// For factor models: factor expected returns
    pub factor_returns: Option<ExpectedReturns>,
    /// For Black-Litterman: prior covariance
    pub prior_covariance: Option<CovarianceMatrix>,
    /// For Black-Litterman: views matrix
    pub views: Option<CovarianceMatrix>,
    /// For Black-Litterman: view confidences
    pub view_confidences: Option<ExpectedReturns>,
    /// For Black-Litterman: risk aversion
    pub risk_aversion: Option<f64>,
    /// Shrinkage intensity
    pub shrinkage_intensity: Option<f64>,
    /// Custom parameters
    pub custom_params: Option<HashMap<String, f64>>,
}

// Manual serde impl for ExpectedReturnsConfig
impl serde::Serialize for ExpectedReturnsConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("ExpectedReturnsConfig", 10)?;
        state.serialize_field("method", &self.method)?;
        state.serialize_field(
            "factor_loadings",
            &self
                .factor_loadings
                .as_ref()
                .map(|m| DMatrixSerializable(m.clone())),
        )?;
        state.serialize_field(
            "factor_returns",
            &self
                .factor_returns
                .as_ref()
                .map(|v| DVectorSerializable(v.clone())),
        )?;
        state.serialize_field(
            "prior_covariance",
            &self
                .prior_covariance
                .as_ref()
                .map(|m| DMatrixSerializable(m.clone())),
        )?;
        state.serialize_field(
            "views",
            &self.views.as_ref().map(|m| DMatrixSerializable(m.clone())),
        )?;
        state.serialize_field(
            "view_confidences",
            &self
                .view_confidences
                .as_ref()
                .map(|v| DVectorSerializable(v.clone())),
        )?;
        state.serialize_field("risk_aversion", &self.risk_aversion)?;
        state.serialize_field("shrinkage_intensity", &self.shrinkage_intensity)?;
        state.serialize_field("custom_params", &self.custom_params)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for ExpectedReturnsConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            method: ExpectedReturnsMethod,
            factor_loadings: Option<DMatrixSerializable>,
            factor_returns: Option<DVectorSerializable>,
            prior_covariance: Option<DMatrixSerializable>,
            views: Option<DMatrixSerializable>,
            view_confidences: Option<DVectorSerializable>,
            risk_aversion: Option<f64>,
            shrinkage_intensity: Option<f64>,
            custom_params: Option<HashMap<String, f64>>,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(ExpectedReturnsConfig {
            method: h.method,
            factor_loadings: h.factor_loadings.map(|m| m.0),
            factor_returns: h.factor_returns.map(|v| v.0),
            prior_covariance: h.prior_covariance.map(|m| m.0),
            views: h.views.map(|m| m.0),
            view_confidences: h.view_confidences.map(|v| v.0),
            risk_aversion: h.risk_aversion,
            shrinkage_intensity: h.shrinkage_intensity,
            custom_params: h.custom_params,
        })
    }
}

/// Expected returns estimation methods
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpectedReturnsMethod {
    SampleMean,
    CAPM,
    FactorModel,
    BlackLitterman,
    Shrinkage,
    Custom,
}

impl Default for ExpectedReturnsConfig {
    fn default() -> Self {
        Self {
            method: ExpectedReturnsMethod::SampleMean,
            factor_loadings: None,
            factor_returns: None,
            prior_covariance: None,
            views: None,
            view_confidences: None,
            risk_aversion: None,
            shrinkage_intensity: None,
            custom_params: None,
        }
    }
}

/// Solver status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolverStatus {
    Optimal,
    Suboptimal,
    Infeasible,
    Unbounded,
    MaxIterations,
    NumericalError,
    NotStarted,
    Running,
}

/// Solver configuration
#[derive(Debug, Clone)]
pub struct SolverConfig {
    /// Maximum iterations
    pub max_iterations: usize,
    /// Convergence tolerance
    pub tolerance: f64,
    /// Whether to use warm start
    pub warm_start: bool,
    /// Initial weights for warm start
    pub initial_weights: Option<Weights>,
    /// Verbose output
    pub verbose: bool,
    /// Solver-specific options
    pub options: HashMap<String, serde_json::Value>,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            max_iterations: 1000,
            tolerance: 1e-8,
            warm_start: false,
            initial_weights: None,
            verbose: false,
            options: HashMap::new(),
        }
    }
}

// Manual serde impl for SolverConfig
impl serde::Serialize for SolverConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("SolverConfig", 7)?;
        state.serialize_field("max_iterations", &self.max_iterations)?;
        state.serialize_field("tolerance", &self.tolerance)?;
        state.serialize_field("warm_start", &self.warm_start)?;
        state.serialize_field(
            "initial_weights",
            &self
                .initial_weights
                .as_ref()
                .map(|v| DVectorSerializable(v.clone())),
        )?;
        state.serialize_field("verbose", &self.verbose)?;
        state.serialize_field("options", &self.options)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for SolverConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            max_iterations: usize,
            tolerance: f64,
            warm_start: bool,
            initial_weights: Option<DVectorSerializable>,
            verbose: bool,
            options: HashMap<String, serde_json::Value>,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(SolverConfig {
            max_iterations: h.max_iterations,
            tolerance: h.tolerance,
            warm_start: h.warm_start,
            initial_weights: h.initial_weights.map(|v| v.0),
            verbose: h.verbose,
            options: h.options,
        })
    }
}

/// Optimization solution
#[derive(Debug, Clone)]
pub struct OptimizationSolution {
    /// Problem ID this solves
    pub problem_id: String,
    /// Optimal weights
    pub weights: Weights,
    /// Objective value at optimum
    pub objective_value: f64,
    /// Solver status
    pub status: SolverStatus,
    /// Number of iterations
    pub iterations: usize,
    /// Solve time in milliseconds
    pub solve_time_ms: f64,
    /// Constraint violations at solution (should be ≤ 0)
    pub constraint_violations: DVector<f64>,
    /// Lagrange multipliers for equality constraints
    pub lagrange_multipliers_equality: Option<DVector<f64>>,
    /// Lagrange multipliers for inequality constraints
    pub lagrange_multipliers_inequality: Option<DVector<f64>>,
    /// Solver-specific diagnostics
    pub diagnostics: Option<HashMap<String, serde_json::Value>>,
    /// Whether solution is optimal (within tolerance)
    pub is_optimal: bool,
    /// Optimality gap (for non-convex problems)
    pub optimality_gap: Option<f64>,
}

// Manual serde impl for OptimizationSolution
impl serde::Serialize for OptimizationSolution {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("OptimizationSolution", 13)?;
        state.serialize_field("problem_id", &self.problem_id)?;
        state.serialize_field("weights", &DVectorSerializable(self.weights.clone()))?;
        state.serialize_field("objective_value", &self.objective_value)?;
        state.serialize_field("status", &self.status)?;
        state.serialize_field("iterations", &self.iterations)?;
        state.serialize_field("solve_time_ms", &self.solve_time_ms)?;
        state.serialize_field(
            "constraint_violations",
            &DVectorSerializable(self.constraint_violations.clone()),
        )?;
        state.serialize_field(
            "lagrange_multipliers_equality",
            &self
                .lagrange_multipliers_equality
                .as_ref()
                .map(|v| DVectorSerializable(v.clone())),
        )?;
        state.serialize_field(
            "lagrange_multipliers_inequality",
            &self
                .lagrange_multipliers_inequality
                .as_ref()
                .map(|v| DVectorSerializable(v.clone())),
        )?;
        state.serialize_field("diagnostics", &self.diagnostics)?;
        state.serialize_field("is_optimal", &self.is_optimal)?;
        state.serialize_field("optimality_gap", &self.optimality_gap)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for OptimizationSolution {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            problem_id: String,
            weights: DVectorSerializable,
            objective_value: f64,
            status: SolverStatus,
            iterations: usize,
            solve_time_ms: f64,
            constraint_violations: DVectorSerializable,
            lagrange_multipliers_equality: Option<DVectorSerializable>,
            lagrange_multipliers_inequality: Option<DVectorSerializable>,
            diagnostics: Option<HashMap<String, serde_json::Value>>,
            is_optimal: bool,
            optimality_gap: Option<f64>,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(OptimizationSolution {
            problem_id: h.problem_id,
            weights: h.weights.0,
            objective_value: h.objective_value,
            status: h.status,
            iterations: h.iterations,
            solve_time_ms: h.solve_time_ms,
            constraint_violations: h.constraint_violations.0,
            lagrange_multipliers_equality: h.lagrange_multipliers_equality.map(|v| v.0),
            lagrange_multipliers_inequality: h.lagrange_multipliers_inequality.map(|v| v.0),
            diagnostics: h.diagnostics,
            is_optimal: h.is_optimal,
            optimality_gap: h.optimality_gap,
        })
    }
}

/// Solver information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub supported_objectives: Vec<ObjectiveType>,
    pub supported_constraints: Vec<ConstraintType>,
    pub handles_non_convex: bool,
    pub provides_certificates: bool,
    pub typical_complexity: SolverComplexity,
    pub recommended_for: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolverComplexity {
    Low,
    Medium,
    High,
}

/// Portfolio performance metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioMetrics {
    /// Expected return
    pub expected_return: f64,
    /// Expected volatility (standard deviation)
    pub volatility: f64,
    /// Sharpe ratio
    pub sharpe_ratio: f64,
    /// Sortino ratio
    pub sortino_ratio: f64,
    /// CVaR at specified confidence level
    pub cvar: f64,
    /// VaR at specified confidence level
    pub var: f64,
    /// Maximum drawdown
    pub max_drawdown: f64,
    /// Calmar ratio
    pub calmar_ratio: f64,
    /// Portfolio variance
    pub variance: f64,
    /// Portfolio skewness
    pub skewness: f64,
    /// Portfolio kurtosis
    pub kurtosis: f64,
    /// Diversification ratio
    pub diversification_ratio: f64,
    /// Effective number of bets
    pub effective_bets: f64,
    /// Concentration (Herfindahl index)
    pub concentration: f64,
    /// Turnover
    pub turnover: f64,
    /// Transaction costs
    pub transaction_costs: f64,
}

/// Portfolio risk decomposition
#[derive(Debug, Clone)]
pub struct RiskDecomposition {
    /// Total portfolio variance
    pub total_variance: f64,
    /// Factor contributions to variance
    pub factor_contributions: DVector<f64>,
    /// Idiosyncratic contributions to variance
    pub idiosyncratic_contributions: DVector<f64>,
    /// Marginal risk contributions
    pub marginal_risk: DVector<f64>,
    /// Component risk contributions (weight * marginal)
    pub component_risk: DVector<f64>,
    /// Risk contribution percentages
    pub risk_contribution_pct: DVector<f64>,
}

// Manual serde impl for RiskDecomposition
impl serde::Serialize for RiskDecomposition {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("RiskDecomposition", 7)?;
        state.serialize_field("total_variance", &self.total_variance)?;
        state.serialize_field(
            "factor_contributions",
            &DVectorSerializable(self.factor_contributions.clone()),
        )?;
        state.serialize_field(
            "idiosyncratic_contributions",
            &DVectorSerializable(self.idiosyncratic_contributions.clone()),
        )?;
        state.serialize_field(
            "marginal_risk",
            &DVectorSerializable(self.marginal_risk.clone()),
        )?;
        state.serialize_field(
            "component_risk",
            &DVectorSerializable(self.component_risk.clone()),
        )?;
        state.serialize_field(
            "risk_contribution_pct",
            &DVectorSerializable(self.risk_contribution_pct.clone()),
        )?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for RiskDecomposition {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            total_variance: f64,
            factor_contributions: DVectorSerializable,
            idiosyncratic_contributions: DVectorSerializable,
            marginal_risk: DVectorSerializable,
            component_risk: DVectorSerializable,
            risk_contribution_pct: DVectorSerializable,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(RiskDecomposition {
            total_variance: h.total_variance,
            factor_contributions: h.factor_contributions.0,
            idiosyncratic_contributions: h.idiosyncratic_contributions.0,
            marginal_risk: h.marginal_risk.0,
            component_risk: h.component_risk.0,
            risk_contribution_pct: h.risk_contribution_pct.0,
        })
    }
}

/// Efficient frontier point
#[derive(Debug, Clone)]
pub struct FrontierPoint {
    /// Expected return
    pub return_: f64,
    /// Volatility
    pub risk: f64,
    /// Portfolio weights
    pub weights: Weights,
    /// Sharpe ratio
    pub sharpe_ratio: f64,
}

// Manual serde impl for FrontierPoint
impl serde::Serialize for FrontierPoint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("FrontierPoint", 4)?;
        state.serialize_field("return_", &self.return_)?;
        state.serialize_field("risk", &self.risk)?;
        state.serialize_field("weights", &DVectorSerializable(self.weights.clone()))?;
        state.serialize_field("sharpe_ratio", &self.sharpe_ratio)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for FrontierPoint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            return_: f64,
            risk: f64,
            weights: DVectorSerializable,
            sharpe_ratio: f64,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(FrontierPoint {
            return_: h.return_,
            risk: h.risk,
            weights: h.weights.0,
            sharpe_ratio: h.sharpe_ratio,
        })
    }
}

/// Efficient frontier
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EfficientFrontier {
    /// Points on the frontier
    pub points: Vec<FrontierPoint>,
    /// Minimum variance portfolio
    pub min_variance: FrontierPoint,
    /// Maximum Sharpe portfolio (if risk-free rate provided)
    pub max_sharpe: Option<FrontierPoint>,
    /// Risk-free rate used
    pub risk_free_rate: Option<f64>,
}

/// Factor model specification
#[derive(Debug, Clone)]
pub struct FactorModel {
    /// Factor names
    pub factor_names: Vec<String>,
    /// Factor loadings (assets × factors)
    pub loadings: FactorLoadings,
    /// Factor covariance matrix (factors × factors)
    pub factor_covariance: FactorCovariance,
    /// Idiosyncratic variance (diagonal)
    pub idiosyncratic_variance: IdiosyncraticVariance,
    /// Factor expected returns
    pub factor_returns: ExpectedReturns,
    /// Number of factors
    pub num_factors: usize,
    /// Number of assets
    pub num_assets: usize,
}

// Manual serde impl for FactorModel
impl serde::Serialize for FactorModel {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("FactorModel", 7)?;
        state.serialize_field("factor_names", &self.factor_names)?;
        state.serialize_field("loadings", &DMatrixSerializable(self.loadings.clone()))?;
        state.serialize_field(
            "factor_covariance",
            &DMatrixSerializable(self.factor_covariance.clone()),
        )?;
        state.serialize_field(
            "idiosyncratic_variance",
            &DVectorSerializable(self.idiosyncratic_variance.clone()),
        )?;
        state.serialize_field(
            "factor_returns",
            &DVectorSerializable(self.factor_returns.clone()),
        )?;
        state.serialize_field("num_factors", &self.num_factors)?;
        state.serialize_field("num_assets", &self.num_assets)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for FactorModel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            factor_names: Vec<String>,
            loadings: DMatrixSerializable,
            factor_covariance: DMatrixSerializable,
            idiosyncratic_variance: DVectorSerializable,
            factor_returns: DVectorSerializable,
            num_factors: usize,
            num_assets: usize,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(FactorModel {
            factor_names: h.factor_names,
            loadings: h.loadings.0,
            factor_covariance: h.factor_covariance.0,
            idiosyncratic_variance: h.idiosyncratic_variance.0,
            factor_returns: h.factor_returns.0,
            num_factors: h.num_factors,
            num_assets: h.num_assets,
        })
    }
}

/// Factor model estimation result
#[derive(Debug, Clone)]
pub struct FactorModelResult {
    /// Estimated factor model
    pub model: FactorModel,
    /// Explained variance ratio per factor
    pub explained_variance: DVector<f64>,
    /// Total explained variance
    pub total_explained_variance: f64,
    /// Residuals (time × assets)
    pub residuals: DMatrix<f64>,
    /// R-squared per asset
    pub r_squared: DVector<f64>,
}

// Manual serde impl for FactorModelResult
impl serde::Serialize for FactorModelResult {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("FactorModelResult", 5)?;
        state.serialize_field("model", &self.model)?;
        state.serialize_field(
            "explained_variance",
            &DVectorSerializable(self.explained_variance.clone()),
        )?;
        state.serialize_field("total_explained_variance", &self.total_explained_variance)?;
        state.serialize_field("residuals", &DMatrixSerializable(self.residuals.clone()))?;
        state.serialize_field("r_squared", &DVectorSerializable(self.r_squared.clone()))?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for FactorModelResult {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            model: FactorModel,
            explained_variance: DVectorSerializable,
            total_explained_variance: f64,
            residuals: DMatrixSerializable,
            r_squared: DVectorSerializable,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(FactorModelResult {
            model: h.model,
            explained_variance: h.explained_variance.0,
            total_explained_variance: h.total_explained_variance,
            residuals: h.residuals.0,
            r_squared: h.r_squared.0,
        })
    }
}

/// Black-Litterman view
#[derive(Debug, Clone)]
pub struct BLView {
    /// View portfolio weights (picker vector)
    pub portfolio: Weights,
    /// View expected return
    pub expected_return: f64,
    /// View confidence (inverse of variance)
    pub confidence: f64,
}

// Manual serde impl for BLView
impl serde::Serialize for BLView {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("BLView", 3)?;
        state.serialize_field("portfolio", &DVectorSerializable(self.portfolio.clone()))?;
        state.serialize_field("expected_return", &self.expected_return)?;
        state.serialize_field("confidence", &self.confidence)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for BLView {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            portfolio: DVectorSerializable,
            expected_return: f64,
            confidence: f64,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(BLView {
            portfolio: h.portfolio.0,
            expected_return: h.expected_return,
            confidence: h.confidence,
        })
    }
}

/// Black-Litterman configuration
#[derive(Debug, Clone)]
pub struct BlackLittermanConfig {
    /// Prior covariance matrix
    pub prior_covariance: CovarianceMatrix,
    /// Risk aversion parameter
    pub risk_aversion: f64,
    /// Market equilibrium weights (market cap weights)
    pub market_weights: Weights,
    /// Views
    pub views: Vec<BLView>,
    /// View uncertainty scaling (tau)
    pub tau: Option<f64>,
}

// Manual serde impl for BlackLittermanConfig
impl serde::Serialize for BlackLittermanConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("BlackLittermanConfig", 5)?;
        state.serialize_field(
            "prior_covariance",
            &DMatrixSerializable(self.prior_covariance.clone()),
        )?;
        state.serialize_field("risk_aversion", &self.risk_aversion)?;
        state.serialize_field(
            "market_weights",
            &DVectorSerializable(self.market_weights.clone()),
        )?;
        state.serialize_field("views", &self.views)?;
        state.serialize_field("tau", &self.tau)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for BlackLittermanConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            prior_covariance: DMatrixSerializable,
            risk_aversion: f64,
            market_weights: DVectorSerializable,
            views: Vec<BLView>,
            tau: Option<f64>,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(BlackLittermanConfig {
            prior_covariance: h.prior_covariance.0,
            risk_aversion: h.risk_aversion,
            market_weights: h.market_weights.0,
            views: h.views,
            tau: h.tau,
        })
    }
}

/// Black-Litterman result
#[derive(Debug, Clone)]
pub struct BlackLittermanResult {
    /// Posterior expected returns
    pub posterior_returns: ExpectedReturns,
    /// Posterior covariance
    pub posterior_covariance: CovarianceMatrix,
    /// Implied equilibrium returns
    pub implied_returns: ExpectedReturns,
    /// View-implied returns
    pub view_implied_returns: ExpectedReturns,
}

// Manual serde impl for BlackLittermanResult
impl serde::Serialize for BlackLittermanResult {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("BlackLittermanResult", 4)?;
        state.serialize_field(
            "posterior_returns",
            &DVectorSerializable(self.posterior_returns.clone()),
        )?;
        state.serialize_field(
            "posterior_covariance",
            &DMatrixSerializable(self.posterior_covariance.clone()),
        )?;
        state.serialize_field(
            "implied_returns",
            &DVectorSerializable(self.implied_returns.clone()),
        )?;
        state.serialize_field(
            "view_implied_returns",
            &DVectorSerializable(self.view_implied_returns.clone()),
        )?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for BlackLittermanResult {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            posterior_returns: DVectorSerializable,
            posterior_covariance: DMatrixSerializable,
            implied_returns: DVectorSerializable,
            view_implied_returns: DVectorSerializable,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(BlackLittermanResult {
            posterior_returns: h.posterior_returns.0,
            posterior_covariance: h.posterior_covariance.0,
            implied_returns: h.implied_returns.0,
            view_implied_returns: h.view_implied_returns.0,
        })
    }
}

/// Objective direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveDirection {
    Maximize,
    Minimize,
}

/// Linear constraint: A * w {=, <=, >=} b
#[derive(Debug, Clone)]
pub struct LinearConstraint {
    /// Constraint matrix (rows = constraints, cols = assets)
    pub a: FactorLoadings,
    /// Right-hand side vector
    pub b: ExpectedReturns,
    /// Constraint sense: "eq", "le", "ge"
    pub sense: ConstraintSense,
}

// Manual serde impl for LinearConstraint
impl serde::Serialize for LinearConstraint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("LinearConstraint", 3)?;
        state.serialize_field("a", &DMatrixSerializable(self.a.clone()))?;
        state.serialize_field("b", &DVectorSerializable(self.b.clone()))?;
        state.serialize_field("sense", &self.sense)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for LinearConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            a: DMatrixSerializable,
            b: DVectorSerializable,
            sense: ConstraintSense,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(LinearConstraint {
            a: h.a.0,
            b: h.b.0,
            sense: h.sense,
        })
    }
}

/// Constraint sense for linear constraints
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConstraintSense {
    /// Equality: A * w = b
    Equal,
    /// Less than or equal: A * w <= b
    LessEqual,
    /// Greater than or equal: A * w >= b
    GreaterEqual,
}

/// Box constraints: lower <= w_i <= upper
#[derive(Debug, Clone)]
pub struct BoxConstraints {
    /// Lower bounds per asset
    pub lower: ExpectedReturns,
    /// Upper bounds per asset
    pub upper: ExpectedReturns,
}

// Manual serde impl for BoxConstraints
impl serde::Serialize for BoxConstraints {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("BoxConstraints", 2)?;
        state.serialize_field("lower", &DVectorSerializable(self.lower.clone()))?;
        state.serialize_field("upper", &DVectorSerializable(self.upper.clone()))?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for BoxConstraints {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            lower: DVectorSerializable,
            upper: DVectorSerializable,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(BoxConstraints {
            lower: h.lower.0,
            upper: h.upper.0,
        })
    }
}

/// Constraint definition for optimization problems
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Constraint {
    /// Constraint type
    pub constraint_type: ConstraintType,
    /// Constraint name for identification
    pub name: String,
    /// Linear constraint
    pub linear: Option<LinearConstraint>,
    /// Box constraints
    pub box_constraints: Option<BoxConstraints>,
    /// Cardinality constraint
    pub cardinality: Option<CardinalityConstraint>,
    /// Turnover constraint
    pub turnover: Option<TurnoverConstraint>,
    /// Sector constraint
    pub sector: Option<SectorConstraint>,
    /// Factor exposure constraint
    pub factor_exposure: Option<FactorExposureConstraint>,
    /// Transaction cost constraint
    pub transaction_cost: Option<TransactionCostConstraint>,
    /// Group constraint
    pub group: Option<GroupConstraint>,
    /// Custom constraint parameters
    pub custom: Option<HashMap<String, serde_json::Value>>,
}

/// Cardinality constraint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardinalityConstraint {
    pub max_positions: usize,
    pub min_weight: f64,
    pub asset_indices: Option<Vec<usize>>,
}

/// Turnover constraint
#[derive(Debug, Clone)]
pub struct TurnoverConstraint {
    pub max_turnover: f64,
    pub previous_weights: Weights,
    pub one_way: Option<bool>,
}

// Manual serde impl for TurnoverConstraint
impl serde::Serialize for TurnoverConstraint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("TurnoverConstraint", 3)?;
        state.serialize_field("max_turnover", &self.max_turnover)?;
        state.serialize_field(
            "previous_weights",
            &DVectorSerializable(self.previous_weights.clone()),
        )?;
        state.serialize_field("one_way", &self.one_way)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for TurnoverConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            max_turnover: f64,
            previous_weights: DVectorSerializable,
            one_way: Option<bool>,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(TurnoverConstraint {
            max_turnover: h.max_turnover,
            previous_weights: h.previous_weights.0,
            one_way: h.one_way,
        })
    }
}

/// Sector constraint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectorConstraint {
    pub sector_map: Vec<String>,
    pub min_weights: HashMap<String, f64>,
    pub max_weights: HashMap<String, f64>,
}

/// Factor exposure constraint
#[derive(Debug, Clone)]
pub struct FactorExposureConstraint {
    pub factor_loadings: FactorLoadings,
    pub target_exposures: ExpectedReturns,
    pub tolerance: f64,
    pub exact: bool,
}

// Manual serde impl for FactorExposureConstraint
impl serde::Serialize for FactorExposureConstraint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("FactorExposureConstraint", 4)?;
        state.serialize_field(
            "factor_loadings",
            &DMatrixSerializable(self.factor_loadings.clone()),
        )?;
        state.serialize_field(
            "target_exposures",
            &DVectorSerializable(self.target_exposures.clone()),
        )?;
        state.serialize_field("tolerance", &self.tolerance)?;
        state.serialize_field("exact", &self.exact)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for FactorExposureConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            factor_loadings: DMatrixSerializable,
            target_exposures: DVectorSerializable,
            tolerance: f64,
            exact: bool,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(FactorExposureConstraint {
            factor_loadings: h.factor_loadings.0,
            target_exposures: h.target_exposures.0,
            tolerance: h.tolerance,
            exact: h.exact,
        })
    }
}

/// Transaction cost constraint
#[derive(Debug, Clone)]
pub struct TransactionCostConstraint {
    pub max_cost: f64,
    pub previous_weights: Weights,
    pub cost_model: TransactionCostModel,
}

// Manual serde impl for TransactionCostConstraint
impl serde::Serialize for TransactionCostConstraint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("TransactionCostConstraint", 3)?;
        state.serialize_field("max_cost", &self.max_cost)?;
        state.serialize_field(
            "previous_weights",
            &DVectorSerializable(self.previous_weights.clone()),
        )?;
        state.serialize_field("cost_model", &self.cost_model)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for TransactionCostConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            max_cost: f64,
            previous_weights: DVectorSerializable,
            cost_model: TransactionCostModel,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(TransactionCostConstraint {
            max_cost: h.max_cost,
            previous_weights: h.previous_weights.0,
            cost_model: h.cost_model,
        })
    }
}

/// Transaction cost models
#[derive(Debug, Clone)]
pub enum TransactionCostModel {
    Linear {
        costs: ExpectedReturns,
    },
    Quadratic {
        costs: ExpectedReturns,
    },
    PiecewiseLinear {
        fixed_costs: ExpectedReturns,
        variable_costs: ExpectedReturns,
        minimum_trade: ExpectedReturns,
    },
}

// Manual serde impl for TransactionCostModel
impl serde::Serialize for TransactionCostModel {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            TransactionCostModel::Linear { costs } => {
                use serde::ser::SerializeStruct;
                let mut state = serializer.serialize_struct("TransactionCostModel", 2)?;
                state.serialize_field("type", "Linear")?;
                state.serialize_field("costs", &DVectorSerializable(costs.clone()))?;
                state.end()
            }
            TransactionCostModel::Quadratic { costs } => {
                use serde::ser::SerializeStruct;
                let mut state = serializer.serialize_struct("TransactionCostModel", 2)?;
                state.serialize_field("type", "Quadratic")?;
                state.serialize_field("costs", &DVectorSerializable(costs.clone()))?;
                state.end()
            }
            TransactionCostModel::PiecewiseLinear {
                fixed_costs,
                variable_costs,
                minimum_trade,
            } => {
                use serde::ser::SerializeStruct;
                let mut state = serializer.serialize_struct("TransactionCostModel", 4)?;
                state.serialize_field("type", "PiecewiseLinear")?;
                state.serialize_field("fixed_costs", &DVectorSerializable(fixed_costs.clone()))?;
                state.serialize_field(
                    "variable_costs",
                    &DVectorSerializable(variable_costs.clone()),
                )?;
                state.serialize_field(
                    "minimum_trade",
                    &DVectorSerializable(minimum_trade.clone()),
                )?;
                state.end()
            }
        }
    }
}

impl<'de> serde::Deserialize<'de> for TransactionCostModel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            #[serde(rename = "type")]
            type_: String,
            costs: Option<DVectorSerializable>,
            fixed_costs: Option<DVectorSerializable>,
            variable_costs: Option<DVectorSerializable>,
            minimum_trade: Option<DVectorSerializable>,
        }
        let h = Helper::deserialize(deserializer)?;
        match h.type_.as_str() {
            "Linear" => Ok(TransactionCostModel::Linear {
                costs: h
                    .costs
                    .ok_or_else(|| serde::de::Error::missing_field("costs"))?
                    .0,
            }),
            "Quadratic" => Ok(TransactionCostModel::Quadratic {
                costs: h
                    .costs
                    .ok_or_else(|| serde::de::Error::missing_field("costs"))?
                    .0,
            }),
            "PiecewiseLinear" => Ok(TransactionCostModel::PiecewiseLinear {
                fixed_costs: h
                    .fixed_costs
                    .ok_or_else(|| serde::de::Error::missing_field("fixed_costs"))?
                    .0,
                variable_costs: h
                    .variable_costs
                    .ok_or_else(|| serde::de::Error::missing_field("variable_costs"))?
                    .0,
                minimum_trade: h
                    .minimum_trade
                    .ok_or_else(|| serde::de::Error::missing_field("minimum_trade"))?
                    .0,
            }),
            _ => Err(serde::de::Error::custom(
                "Unknown TransactionCostModel type",
            )),
        }
    }
}

/// Group constraint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupConstraint {
    pub groups: Vec<String>,
    pub min_weights: HashMap<String, f64>,
    pub max_weights: HashMap<String, f64>,
    pub exclusive: bool,
}
