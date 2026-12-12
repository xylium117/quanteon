//! Fluent builder API for portfolio optimization
//!
//! Provides a clean, chainable API for constructing and solving
//! portfolio optimization problems.

use crate::{
    analytics::PortfolioAnalytics,
    constraints::ConstraintBuilder,
    objectives::create_objective,
    returns::{BlackLittermanEstimator, ReturnsEstimatorFactory},
    risk::RiskModelFactory,
    solvers::SolverFactory,
    types::{
        AssetId, BLView, BlackLittermanConfig, Constraint, CovarianceMatrix, DMatrix, DVector,
        DVectorSerializable, EfficientFrontier, ExpectedReturns, ExpectedReturnsConfig,
        ExpectedReturnsMethod, ObjectiveConfig, ObjectiveType, PortfolioMetrics, RiskDecomposition,
        RiskModelConfig, SolverConfig, SolverStatus, Weights,
    },
};
use serde::Deserialize;
use thiserror::Error;
use uuid::Uuid;

/// Result of a portfolio optimization
#[derive(Debug, Clone)]
pub struct OptimizationResult {
    /// Problem ID
    pub problem_id: String,
    /// Optimal weights
    pub weights: Weights,
    /// Objective value at optimum
    pub objective_value: f64,
    /// Portfolio metrics
    pub metrics: PortfolioMetrics,
    /// Risk decomposition
    pub risk_decomposition: RiskDecomposition,
    /// Solver status
    pub status: SolverStatus,
    /// Solve time in milliseconds
    pub solve_time_ms: f64,
    /// Number of iterations
    pub iterations: usize,
    /// Efficient frontier (if requested)
    pub efficient_frontier: Option<EfficientFrontier>,
    /// Diagnostic report
    pub diagnostics: crate::analytics::DiagnosticReport,
}

// Manual serde impl for OptimizationResult
impl serde::Serialize for OptimizationResult {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("OptimizationResult", 10)?;
        state.serialize_field("problem_id", &self.problem_id)?;
        state.serialize_field("weights", &DVectorSerializable(self.weights.clone()))?;
        state.serialize_field("objective_value", &self.objective_value)?;
        state.serialize_field("metrics", &self.metrics)?;
        state.serialize_field("risk_decomposition", &self.risk_decomposition)?;
        state.serialize_field("status", &self.status)?;
        state.serialize_field("solve_time_ms", &self.solve_time_ms)?;
        state.serialize_field("iterations", &self.iterations)?;
        state.serialize_field("efficient_frontier", &self.efficient_frontier)?;
        state.serialize_field("diagnostics", &self.diagnostics)?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for OptimizationResult {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            problem_id: String,
            weights: DVectorSerializable,
            objective_value: f64,
            metrics: PortfolioMetrics,
            risk_decomposition: RiskDecomposition,
            status: SolverStatus,
            solve_time_ms: f64,
            iterations: usize,
            efficient_frontier: Option<EfficientFrontier>,
            diagnostics: crate::analytics::DiagnosticReport,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(OptimizationResult {
            problem_id: h.problem_id,
            weights: h.weights.0,
            objective_value: h.objective_value,
            metrics: h.metrics,
            risk_decomposition: h.risk_decomposition,
            status: h.status,
            solve_time_ms: h.solve_time_ms,
            iterations: h.iterations,
            efficient_frontier: h.efficient_frontier,
            diagnostics: h.diagnostics,
        })
    }
}

/// Builder for portfolio optimization problems
pub struct PortfolioBuilder {
    /// Number of assets
    n_assets: Option<usize>,
    /// Asset identifiers
    asset_ids: Option<Vec<AssetId>>,
    /// Expected returns
    expected_returns: Option<ExpectedReturns>,
    /// Covariance matrix
    covariance: Option<CovarianceMatrix>,
    /// Returns history for analytics
    returns_history: Option<DMatrix<f64>>,
    /// Risk-free rate
    risk_free_rate: f64,
    /// Objective configuration
    objective_config: ObjectiveConfig,
    /// Constraints
    constraints: Vec<Constraint>,
    /// Solver configuration
    solver_config: SolverConfig,
    /// Solver type preference
    solver_type: Option<String>,
    /// Risk model configuration
    risk_model_config: RiskModelConfig,
    /// Expected returns configuration
    returns_config: ExpectedReturnsConfig,
    /// Previous weights for turnover/transaction costs
    previous_weights: Option<Weights>,
    /// Benchmark weights for attribution
    benchmark_weights: Option<Weights>,
    /// Factor loadings for risk decomposition
    factor_loadings: Option<DMatrix<f64>>,
    /// Factor covariance for risk decomposition
    factor_covariance: Option<DMatrix<f64>>,
    /// Whether to compute efficient frontier
    compute_frontier: bool,
    /// Number of frontier points
    frontier_points: usize,
    /// Whether to use Black-Litterman
    use_black_litterman: bool,
    /// Black-Litterman views
    bl_views: Vec<BLView>,
    /// Black-Litterman market weights
    bl_market_weights: Option<Weights>,
    /// Black-Litterman risk aversion
    bl_risk_aversion: Option<f64>,
    /// Black-Litterman tau
    bl_tau: Option<f64>,
    /// Black-Litterman prior covariance
    bl_prior_cov: Option<CovarianceMatrix>,
    /// Transaction costs per asset
    transaction_costs: Option<DVector<f64>>,
    /// Sector mapping
    sector_map: Option<Vec<String>>,
}

impl Default for PortfolioBuilder {
    fn default() -> Self {
        Self {
            n_assets: None,
            asset_ids: None,
            expected_returns: None,
            covariance: None,
            returns_history: None,
            risk_free_rate: 0.02,
            objective_config: ObjectiveConfig::default(),
            constraints: Vec::new(),
            solver_config: SolverConfig::default(),
            solver_type: None,
            risk_model_config: RiskModelConfig::default(),
            returns_config: ExpectedReturnsConfig::default(),
            previous_weights: None,
            benchmark_weights: None,
            factor_loadings: None,
            factor_covariance: None,
            compute_frontier: false,
            frontier_points: 50,
            use_black_litterman: false,
            bl_views: Vec::new(),
            bl_market_weights: None,
            bl_risk_aversion: None,
            bl_tau: None,
            bl_prior_cov: None,
            transaction_costs: None,
            sector_map: None,
        }
    }
}

impl PortfolioBuilder {
    /// Create a new portfolio builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set number of assets (required if not providing data directly)
    pub fn n_assets(mut self, n: usize) -> Self {
        self.n_assets = Some(n);
        self
    }

    /// Set asset identifiers
    pub fn asset_ids(mut self, ids: Vec<AssetId>) -> Self {
        self.n_assets = Some(ids.len());
        self.asset_ids = Some(ids);
        self
    }

    /// Set expected returns directly
    pub fn expected_returns(mut self, returns: ExpectedReturns) -> Self {
        self.n_assets = Some(returns.len());
        self.expected_returns = Some(returns);
        self
    }

    /// Set covariance matrix directly
    pub fn covariance(mut self, cov: CovarianceMatrix) -> Self {
        self.covariance = Some(cov);
        self
    }

    /// Set returns history (T x N matrix: time x assets)
    pub fn returns_history(mut self, history: DMatrix<f64>) -> Self {
        self.n_assets = Some(history.ncols());
        self.returns_history = Some(history);
        self
    }

    /// Set risk-free rate
    pub fn risk_free_rate(mut self, rate: f64) -> Self {
        self.risk_free_rate = rate;
        self
    }

    /// Set objective type
    pub fn objective(mut self, obj_type: ObjectiveType) -> Self {
        self.objective_config.objective_type = obj_type;
        self
    }

    /// Set risk aversion (for mean-variance)
    pub fn risk_aversion(mut self, lambda: f64) -> Self {
        self.objective_config.risk_aversion = Some(lambda);
        self
    }

    /// Set target return (for max-sharpe/min-variance)
    pub fn target_return(mut self, target: f64) -> Self {
        self.objective_config.target_return = Some(target);
        self
    }

    /// Set target risk (for max-return)
    pub fn target_risk(mut self, target: f64) -> Self {
        self.objective_config.target_risk = Some(target);
        self
    }

    /// Set confidence level (for CVaR)
    pub fn confidence_level(mut self, level: f64) -> Self {
        self.objective_config.confidence_level = Some(level);
        self
    }

    /// Add a linear equality constraint: A * w = b
    pub fn constraint_eq(mut self, a: DMatrix<f64>, b: DVector<f64>) -> Self {
        self.constraints.push(ConstraintBuilder::linear_eq(a, b));
        self
    }

    /// Add a linear inequality constraint: A * w <= b
    pub fn constraint_le(mut self, a: DMatrix<f64>, b: DVector<f64>) -> Self {
        self.constraints.push(ConstraintBuilder::linear_le(a, b));
        self
    }

    /// Add a linear inequality constraint: A * w >= b
    pub fn constraint_ge(mut self, a: DMatrix<f64>, b: DVector<f64>) -> Self {
        self.constraints.push(ConstraintBuilder::linear_ge(a, b));
        self
    }

    /// Add box constraints (lower <= w_i <= upper)
    pub fn box_constraints(mut self, lower: DVector<f64>, upper: DVector<f64>) -> Self {
        self.constraints
            .push(ConstraintBuilder::box_constraints(lower, upper));
        self
    }

    /// Add long-only constraint (weights >= 0)
    pub fn long_only(mut self) -> Self {
        if let Some(n) = self.n_assets {
            self.constraints.push(ConstraintBuilder::long_only(n));
        }
        self
    }

    /// Add budget constraint (weights sum to 1)
    pub fn budget(mut self, sum: f64) -> Self {
        if let Some(n) = self.n_assets {
            self.constraints.push(ConstraintBuilder::budget(n, sum));
        }
        self
    }

    /// Add max weight constraint
    pub fn max_weight(mut self, max: f64) -> Self {
        if let Some(n) = self.n_assets {
            self.constraints.push(ConstraintBuilder::max_weight(n, max));
        }
        self
    }

    /// Add cardinality constraint
    pub fn cardinality(mut self, max_positions: usize, min_weight: f64) -> Self {
        if let Some(n) = self.n_assets {
            self.constraints
                .push(ConstraintBuilder::cardinality(n, max_positions, min_weight));
        }
        self
    }

    /// Add turnover constraint
    pub fn turnover(mut self, max_turnover: f64, previous: Weights) -> Self {
        self.previous_weights = Some(previous.clone());
        self.constraints
            .push(ConstraintBuilder::turnover(max_turnover, previous));
        self
    }

    /// Add sector constraints
    pub fn sector_constraints(
        mut self,
        sector_map: Vec<String>,
        min_weights: std::collections::HashMap<String, f64>,
        max_weights: std::collections::HashMap<String, f64>,
    ) -> Self {
        self.sector_map = Some(sector_map.clone());
        self.constraints.push(ConstraintBuilder::sector(
            sector_map,
            min_weights,
            max_weights,
        ));
        self
    }

    /// Add factor exposure constraints
    pub fn factor_exposure(
        mut self,
        loadings: DMatrix<f64>,
        targets: DVector<f64>,
        tolerance: f64,
    ) -> Self {
        self.factor_loadings = Some(loadings.clone());
        self.constraints.push(ConstraintBuilder::factor_exposure(
            loadings, targets, tolerance,
        ));
        self
    }

    /// Add transaction cost constraints
    pub fn transaction_costs(
        mut self,
        max_cost: f64,
        previous: Weights,
        cost_model: crate::types::TransactionCostModel,
    ) -> Self {
        self.previous_weights = Some(previous.clone());
        self.constraints.push(ConstraintBuilder::transaction_cost(
            max_cost, previous, cost_model,
        ));
        self
    }

    /// Set solver type
    pub fn solver(mut self, solver_type: &str) -> Self {
        self.solver_type = Some(solver_type.to_string());
        self
    }

    /// Set solver configuration
    pub fn solver_config(mut self, config: SolverConfig) -> Self {
        self.solver_config = config;
        self
    }

    /// Set risk model configuration
    pub fn risk_model(mut self, config: RiskModelConfig) -> Self {
        self.risk_model_config = config;
        self
    }

    /// Set expected returns estimation method
    pub fn returns_method(mut self, method: ExpectedReturnsMethod) -> Self {
        self.returns_config.method = method;
        self
    }

    /// Set previous weights for turnover calculation
    pub fn previous_weights(mut self, weights: Weights) -> Self {
        self.previous_weights = Some(weights);
        self
    }

    /// Set benchmark weights for attribution
    pub fn benchmark_weights(mut self, weights: Weights) -> Self {
        self.benchmark_weights = Some(weights);
        self
    }

    /// Set factor loadings for risk decomposition
    pub fn factor_loadings(mut self, loadings: DMatrix<f64>) -> Self {
        self.factor_loadings = Some(loadings);
        self
    }

    /// Set factor covariance for risk decomposition
    pub fn factor_covariance(mut self, cov: DMatrix<f64>) -> Self {
        self.factor_covariance = Some(cov);
        self
    }

    /// Enable efficient frontier computation
    pub fn efficient_frontier(mut self, n_points: usize) -> Self {
        self.compute_frontier = true;
        self.frontier_points = n_points;
        self
    }

    /// Add Black-Litterman view
    pub fn bl_view(mut self, portfolio: Weights, expected_return: f64, confidence: f64) -> Self {
        self.use_black_litterman = true;
        self.bl_views.push(BLView {
            portfolio,
            expected_return,
            confidence,
        });
        self
    }

    /// Set Black-Litterman market weights
    pub fn bl_market_weights(mut self, weights: Weights) -> Self {
        self.use_black_litterman = true;
        self.bl_market_weights = Some(weights);
        self
    }

    /// Set Black-Litterman risk aversion
    pub fn bl_risk_aversion(mut self, ra: f64) -> Self {
        self.use_black_litterman = true;
        self.bl_risk_aversion = Some(ra);
        self
    }

    /// Set Black-Litterman tau
    pub fn bl_tau(mut self, tau: f64) -> Self {
        self.use_black_litterman = true;
        self.bl_tau = Some(tau);
        self
    }

    /// Set Black-Litterman prior covariance
    pub fn bl_prior_cov(mut self, cov: CovarianceMatrix) -> Self {
        self.use_black_litterman = true;
        self.bl_prior_cov = Some(cov);
        self
    }

    /// Set transaction costs per asset
    pub fn tx_costs(mut self, costs: DVector<f64>) -> Self {
        self.transaction_costs = Some(costs);
        self
    }

    /// Solve the optimization problem
    pub fn solve(self) -> Result<OptimizationResult, BuilderError> {
        // Validate
        let _n = self.n_assets.ok_or(BuilderError::MissingAssets)?;

        // Get or estimate expected returns
        let expected_returns = if let Some(er) = self.expected_returns {
            er
        } else if let Some(history) = &self.returns_history {
            let estimator = ReturnsEstimatorFactory::create(self.returns_config.method);
            estimator.estimate(history)?
        } else {
            return Err(BuilderError::MissingExpectedReturns);
        };

        // Get or estimate covariance
        let covariance = if let Some(cov) = self.covariance {
            cov
        } else if let Some(history) = &self.returns_history {
            let risk_model = RiskModelFactory::create(self.risk_model_config.cov_type);
            risk_model.estimate(history, &self.risk_model_config)?
        } else {
            return Err(BuilderError::MissingCovariance);
        };

        // Apply Black-Litterman if requested
        let (final_returns, final_cov) = if self.use_black_litterman {
            let prior_cov = self.bl_prior_cov.unwrap_or(covariance.clone());
            let market_weights = self
                .bl_market_weights
                .ok_or(BuilderError::MissingMarketWeights)?;
            let risk_aversion = self.bl_risk_aversion.unwrap_or(1.0);
            let tau = self.bl_tau;

            let bl_config = BlackLittermanConfig {
                prior_covariance: prior_cov,
                risk_aversion,
                market_weights,
                views: self.bl_views.clone(),
                tau,
            };

            let estimator = BlackLittermanEstimator::new(bl_config);
            let result = estimator.estimate()?;
            (result.posterior_returns, result.posterior_covariance)
        } else {
            (expected_returns, covariance)
        };

        // Create objective function
        let objective = create_objective(self.objective_config);

        // Create solver
        let solver = SolverFactory::create(self.solver_type.as_deref().unwrap_or("admm"));

        // Solve
        let solution = solver.solve(
            &*objective,
            &final_returns,
            &final_cov,
            &self.constraints,
            &self.solver_config,
        )?;

        // Compute metrics
        let metrics = PortfolioAnalytics::compute_metrics(
            &solution.weights,
            &final_returns,
            &final_cov,
            self.returns_history.as_ref(),
            self.risk_free_rate,
        )?;

        // Compute risk decomposition
        let risk_decomposition = PortfolioAnalytics::risk_decomposition(
            &solution.weights,
            &final_cov,
            self.factor_loadings.as_ref(),
            self.factor_covariance.as_ref(),
        )?;

        // Compute efficient frontier if requested
        let efficient_frontier = if self.compute_frontier {
            Some(PortfolioAnalytics::efficient_frontier(
                &final_returns,
                &final_cov,
                Some(self.risk_free_rate),
                self.frontier_points,
                &self.constraints,
            )?)
        } else {
            None
        };

        // Compute diagnostics
        let diagnostics = crate::analytics::Diagnostics::check_portfolio(
            &solution.weights,
            &final_cov,
            &final_returns,
        );

        Ok(OptimizationResult {
            problem_id: Uuid::new_v4().to_string(),
            weights: solution.weights,
            objective_value: solution.objective_value,
            metrics,
            risk_decomposition,
            status: solution.status,
            solve_time_ms: solution.solve_time_ms,
            iterations: solution.iterations,
            efficient_frontier,
            diagnostics,
        })
    }
}

/// Quick optimization with sensible defaults
pub fn quick(
    returns: &ExpectedReturns,
    covariance: &CovarianceMatrix,
    objective: ObjectiveType,
) -> Result<OptimizationResult, BuilderError> {
    let n = returns.len();
    PortfolioBuilder::new()
        .n_assets(n)
        .expected_returns(returns.clone())
        .covariance(covariance.clone())
        .objective(objective)
        .long_only()
        .budget(1.0)
        .solve()
}

/// Errors for the builder
#[derive(Debug, Error)]
pub enum BuilderError {
    #[error("Number of assets not specified")]
    MissingAssets,
    #[error("Expected returns not provided")]
    MissingExpectedReturns,
    #[error("Covariance matrix not provided")]
    MissingCovariance,
    #[error("Market weights required for Black-Litterman")]
    MissingMarketWeights,
    #[error("Returns estimation failed: {0}")]
    ReturnsEstimationFailed(String),
    #[error("Risk estimation failed: {0}")]
    RiskEstimationFailed(String),
    #[error("Optimization failed: {0}")]
    OptimizationFailed(String),
    #[error("Analytics failed: {0}")]
    AnalyticsFailed(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

impl From<crate::returns::ReturnsError> for BuilderError {
    fn from(e: crate::returns::ReturnsError) -> Self {
        BuilderError::ReturnsEstimationFailed(e.to_string())
    }
}

impl From<crate::risk::RiskError> for BuilderError {
    fn from(e: crate::risk::RiskError) -> Self {
        BuilderError::RiskEstimationFailed(e.to_string())
    }
}

impl From<crate::solvers::SolverError> for BuilderError {
    fn from(e: crate::solvers::SolverError) -> Self {
        BuilderError::OptimizationFailed(e.to_string())
    }
}

impl From<crate::analytics::AnalyticsError> for BuilderError {
    fn from(e: crate::analytics::AnalyticsError) -> Self {
        BuilderError::AnalyticsFailed(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{DMatrix, DVector};

    #[test]
    fn test_quick_optimization() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let result = quick(&returns, &cov, ObjectiveType::MeanVariance).unwrap();
        assert_eq!(result.weights.len(), 3);
        assert!(result.weights.sum() > 0.99 && result.weights.sum() < 1.01);
        assert!(result.weights.iter().all(|&w| w >= -1e-6));
    }

    #[test]
    fn test_builder_long_only() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let result = PortfolioBuilder::new()
            .n_assets(3)
            .expected_returns(returns)
            .covariance(cov)
            .objective(ObjectiveType::MinVariance)
            .long_only()
            .budget(1.0)
            .solve()
            .unwrap();

        assert!(result.weights.iter().all(|&w| w >= -1e-6));
    }

    #[test]
    fn test_builder_with_turnover() {
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );
        let previous = DVector::from_vec(vec![0.4, 0.3, 0.3]);

        let result = PortfolioBuilder::new()
            .n_assets(3)
            .expected_returns(returns)
            .covariance(cov)
            .objective(ObjectiveType::MaxSharpe)
            .turnover(0.2, previous.clone())
            .long_only()
            .budget(1.0)
            .solve()
            .unwrap();

        let turn = crate::analytics::PortfolioAnalytics::turnover(&result.weights, &previous);
        assert!(turn <= 0.2 + 1e-6);
    }
}
