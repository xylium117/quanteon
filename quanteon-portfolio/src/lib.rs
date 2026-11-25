//! Quanteon Portfolio Optimization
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

pub mod analytics;
pub mod builder;
pub mod constraints;
pub mod objectives;
pub mod returns;
pub mod risk;
pub mod solvers;

pub use builder::PortfolioBuilder;
pub use constraints::*;
pub use objectives::*;
pub use returns::*;
pub use risk::*;
pub use solvers::*;

/// Core portfolio types
pub mod types {
    use nalgebra::{DMatrix, DVector};
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;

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
            }
        }
    }

    /// Expected returns estimation configuration
    #[derive(Debug, Clone, Serialize, Deserialize)]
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
        pub views: Option<DMatrix<f64>>,
        /// For Black-Litterman: view confidences
        pub view_confidences: Option<DVector<f64>>,
        /// For Black-Litterman: risk aversion
        pub risk_aversion: Option<f64>,
        /// Shrinkage intensity
        pub shrinkage_intensity: Option<f64>,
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
    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Optimization solution
    #[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Efficient frontier point
    #[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Factor model estimation result
    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Black-Litterman view
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct BLView {
        /// View portfolio weights (picker vector)
        pub portfolio: Weights,
        /// View expected return
        pub expected_return: f64,
        /// View confidence (inverse of variance)
        pub confidence: f64,
    }

    /// Black-Litterman configuration
    #[derive(Debug, Clone, Serialize, Deserialize)]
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

    /// Black-Litterman result
    #[derive(Debug, Clone, Serialize, Deserialize)]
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
}

/// Re-export core types for convenience
pub use types::*;