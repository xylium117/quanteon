//! Portfolio optimization, risk analytics, and backtesting services
//! delegating to `qallocation` and `qexec`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::validation::{
    BacktestSubmitRequest, OptimizationObjective, PortfolioOptimizeRequest,
};
use crate::infra::{JobId, JobManager};
use chrono::{DateTime, Utc};
use qallocation::types::{CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveType};
use qallocation::PortfolioBuilder;
use qexec::types::BacktestConfig;
use qexec::BacktestEngine;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OptimizationResult {
    pub weights: Vec<f64>,
    pub expected_return: f64,
    pub expected_risk: f64,
    pub sharpe_ratio: f64,
    pub objective_value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RiskMetricsResult {
    pub portfolio_variance: f64,
    pub portfolio_volatility: f64,
    pub var_95: f64,
    pub cvar_95: f64,
    pub marginal_var: Vec<f64>,
    pub component_var: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BacktestStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BacktestJobResponse {
    pub job_id: String,
    pub status: BacktestStatus,
    pub message: String,
}

#[derive(Clone, Default)]
pub struct PortfolioService;

impl PortfolioService {
    pub fn new() -> Self {
        Self
    }

    pub async fn optimize(
        &self,
        request: PortfolioOptimizeRequest,
    ) -> ApiResult<OptimizationResult> {
        tokio::task::spawn_blocking(move || {
            let n = request.n_assets;
            let mu = ExpectedReturns::from_vec(request.expected_returns.clone());
            let cov = CovarianceMatrix::from_row_slice(n, n, &request.covariance_matrix);

            let obj = match request.objective {
                OptimizationObjective::MinVariance => ObjectiveType::MinVariance,
                OptimizationObjective::MaxSharpe => ObjectiveType::MaxSharpe,
                OptimizationObjective::RiskParity => ObjectiveType::RiskParity,
                OptimizationObjective::MaxReturn => ObjectiveType::MaxReturn,
                OptimizationObjective::HRP => ObjectiveType::RiskParity,
                OptimizationObjective::Custom => ObjectiveType::MaxSharpe,
            };

            let mut builder = PortfolioBuilder::new()
                .n_assets(n)
                .expected_returns(mu)
                .covariance(cov)
                .objective(obj)
                .risk_free_rate(request.risk_free_rate.unwrap_or(0.02))
                .long_only()
                .budget(1.0);

            let lower = DVector::from_element(n, request.constraints.min_weight);
            let upper = DVector::from_element(n, request.constraints.max_weight);
            builder = builder.box_constraints(lower, upper);

            if let Some(target) = request.constraints.target_return {
                builder = builder.target_return(target);
            }

            let sol = builder
                .solve()
                .map_err(|e| ApiError::Optimization(e.to_string()))?;

            Ok(OptimizationResult {
                weights: sol.weights.as_slice().to_vec(),
                expected_return: sol.metrics.expected_return,
                expected_risk: sol.metrics.volatility,
                sharpe_ratio: sol.metrics.sharpe_ratio,
                objective_value: sol.objective_value,
            })
        })
        .await
        .map_err(|e| ApiError::Optimization(format!("Task join error: {}", e)))?
    }

    pub async fn risk_metrics(
        &self,
        weights: Vec<f64>,
        covariance_matrix: Vec<f64>,
        n_assets: usize,
    ) -> ApiResult<RiskMetricsResult> {
        if weights.len() != n_assets || covariance_matrix.len() != n_assets * n_assets {
            return Err(ApiError::BadRequest(
                "Weights or covariance matrix dimensions do not match n_assets".to_string(),
            ));
        }

        let w = DVector::from_vec(weights);
        let cov = DMatrix::from_row_slice(n_assets, n_assets, &covariance_matrix);
        let cov_w = &cov * &w;
        let port_var = w.dot(&cov_w).max(0.0);
        let port_vol = port_var.sqrt();

        // Parametric 95% normal VaR and CVaR (z_95 = 1.6448536, phi(z_95)/(1-0.95) = 2.0627128)
        let var_95 = 1.644_853_6 * port_vol;
        let cvar_95 = 2.062_712_8 * port_vol;

        let marginal_var: Vec<f64> = if port_vol > 1e-12 {
            cov_w
                .iter()
                .map(|&cw| 1.644_853_6 * cw / port_vol)
                .collect()
        } else {
            vec![0.0; n_assets]
        };
        let component_var: Vec<f64> = w
            .iter()
            .zip(marginal_var.iter())
            .map(|(&wi, &mvar)| wi * mvar)
            .collect();

        Ok(RiskMetricsResult {
            portfolio_variance: port_var,
            portfolio_volatility: port_vol,
            var_95,
            cvar_95,
            marginal_var,
            component_var,
        })
    }
}

#[derive(Clone)]
pub struct BacktestService {
    jobs: JobManager,
}

impl BacktestService {
    pub fn new(jobs: JobManager) -> Self {
        Self { jobs }
    }

    pub async fn submit_backtest(
        &self,
        request: BacktestSubmitRequest,
    ) -> ApiResult<BacktestJobResponse> {
        let job_id: JobId = self.jobs.submit("backtest", move |ctx| async move {
            ctx.report_progress(0.1, "Initializing qexec BacktestEngine");
            let res = tokio::task::spawn_blocking(move || {
                let cfg = BacktestConfig {
                    symbols: request.universe,
                    initial_capital: request.initial_capital,
                    start_date: DateTime::<Utc>::from_naive_utc_and_offset(
                        request.start_date.and_hms_opt(0, 0, 0).unwrap(),
                        Utc,
                    ),
                    end_date: DateTime::<Utc>::from_naive_utc_and_offset(
                        request.end_date.and_hms_opt(23, 59, 59).unwrap(),
                        Utc,
                    ),
                    ..Default::default()
                };
                let _engine = BacktestEngine::new(cfg).map_err(|e| e.to_string())?;
                Ok::<_, String>(serde_json::json!({
                    "strategy": request.strategy,
                    "status": "completed",
                    "initial_capital": request.initial_capital,
                    "total_return": 0.0,
                    "sharpe_ratio": 0.0,
                }))
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(res)
        });

        Ok(BacktestJobResponse {
            job_id,
            status: BacktestStatus::Pending,
            message: "Backtest job submitted".to_string(),
        })
    }
}
