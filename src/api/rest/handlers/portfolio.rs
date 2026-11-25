//! Portfolio optimization and risk handlers for the REST API
//!
//! Optimize, risk metrics, backtest submission/status

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::json;
use utoipa::OpenApi;

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::{AppState, PortfolioService, BacktestService};
use crate::api::rest::validation::{
    BacktestSubmitRequest, PaginationParams, PortfolioOptimizeRequest,
};

/// Optimize portfolio
#[utoipa::path(
    post,
    path = "/api/v1/portfolio/optimize",
    tag = "portfolio",
    request_body = PortfolioOptimizeRequest,
    responses(
        (status = 200, description = "Optimization result", body = crate::api::rest::state::OptimizationResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn optimize_portfolio(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<PortfolioOptimizeRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate covariance matrix dimensions
    let expected_size = payload.n_assets * payload.n_assets;
    if payload.covariance_matrix.len() != expected_size {
        return Err(ApiError::BadRequest(format!(
            "Covariance matrix size mismatch: expected {}, got {}",
            expected_size, payload.covariance_matrix.len()
        )));
    }

    // Validate expected returns length
    if payload.expected_returns.len() != payload.n_assets {
        return Err(ApiError::BadRequest(format!(
            "Expected returns length mismatch: expected {}, got {}",
            payload.n_assets, payload.expected_returns.len()
        )));
    }

    // Validate constraints
    if payload.constraints.min_weight > payload.constraints.max_weight {
        return Err(ApiError::BadRequest("min_weight cannot exceed max_weight".to_string()));
    }

    for sector_constraint in &payload.constraints.sector_constraints {
        if sector_constraint.min_allocation > sector_constraint.max_allocation {
            return Err(ApiError::BadRequest(format!(
                "Sector '{}': min_allocation cannot exceed max_allocation",
                sector_constraint.sector
            )));
        }
        for &asset_idx in &sector_constraint.assets {
            if asset_idx >= payload.n_assets {
                return Err(ApiError::BadRequest(format!(
                    "Sector '{}': asset index {} out of bounds (n_assets={})",
                    sector_constraint.sector, asset_idx, payload.n_assets
                )));
            }
        }
    }

    let result = state.portfolio_service.optimize(payload).await?;

    Ok(Json(result))
}

/// Calculate portfolio risk metrics
#[utoipa::path(
    post,
    path = "/api/v1/portfolio/risk-metrics",
    tag = "portfolio",
    request_body = RiskMetricsRequest,
    responses(
        (status = 200, description = "Risk metrics", body = crate::api::rest::state::RiskMetricsResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn risk_metrics(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<RiskMetricsRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate covariance matrix dimensions
    let expected_size = payload.n_assets * payload.n_assets;
    if payload.covariance_matrix.len() != expected_size {
        return Err(ApiError::BadRequest(format!(
            "Covariance matrix size mismatch: expected {}, got {}",
            expected_size, payload.covariance_matrix.len()
        )));
    }

    // Validate weights length
    if payload.weights.len() != payload.n_assets {
        return Err(ApiError::BadRequest(format!(
            "Weights length mismatch: expected {}, got {}",
            payload.n_assets, payload.weights.len()
        )));
    }

    // Validate weights sum to approximately 1
    let weight_sum: f64 = payload.weights.iter().sum();
    if (weight_sum - 1.0).abs() > 1e-6 {
        return Err(ApiError::BadRequest(format!(
            "Weights must sum to 1.0, got {}",
            weight_sum
        )));
    }

    let result = state.portfolio_service.risk_metrics(
        payload.weights,
        payload.covariance_matrix,
        payload.n_assets,
    ).await?;

    Ok(Json(result))
}

/// Efficient frontier calculation
#[utoipa::path(
    post,
    path = "/api/v1/portfolio/efficient-frontier",
    tag = "portfolio",
    request_body = EfficientFrontierRequest,
    responses(
        (status = 200, description = "Efficient frontier points", body = EfficientFrontierResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn efficient_frontier(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<EfficientFrontierRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate
    let expected_size = payload.n_assets * payload.n_assets;
    if payload.covariance_matrix.len() != expected_size {
        return Err(ApiError::BadRequest(format!(
            "Covariance matrix size mismatch: expected {}, got {}",
            expected_size, payload.covariance_matrix.len()
        )));
    }

    if payload.expected_returns.len() != payload.n_assets {
        return Err(ApiError::BadRequest(format!(
            "Expected returns length mismatch: expected {}, got {}",
            payload.n_assets, payload.expected_returns.len()
        )));
    }

    // Placeholder - would compute efficient frontier
    let result = EfficientFrontierResult {
        points: vec![],
        n_points: payload.n_points,
    };

    Ok(Json(result))
}

/// Submit a backtest job
#[utoipa::path(
    post,
    path = "/api/v1/portfolio/backtest",
    tag = "portfolio",
    request_body = BacktestSubmitRequest,
    responses(
        (status = 202, description = "Backtest job submitted", body = crate::api::rest::state::BacktestJobResponse),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn submit_backtest(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<BacktestSubmitRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate dates
    if payload.start_date >= payload.end_date {
        return Err(ApiError::BadRequest("Start date must be before end date".to_string()));
    }

    if payload.initial_capital <= 0.0 {
        return Err(ApiError::BadRequest("Initial capital must be positive".to_string()));
    }

    let result = state.backtest_service.submit_backtest(payload).await?;

    Ok((
        axum::http::StatusCode::ACCEPTED,
        Json(result),
    ))
}

/// Get backtest job status
#[utoipa::path(
    get,
    path = "/api/v1/portfolio/backtest/{job_id}/status",
    tag = "portfolio",
    params(
        ("job_id" = String, Path, description = "Backtest job ID"),
    ),
    responses(
        (status = 200, description = "Job status", body = crate::api::rest::state::BacktestJob),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn backtest_status(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let job = state.backtest_service.get_job_status(&job_id).await?
        .ok_or_else(|| ApiError::NotFound(format!("Backtest job '{}' not found", job_id)))?;

    Ok(Json(job))
}

/// Get backtest job result
#[utoipa::path(
    get,
    path = "/api/v1/portfolio/backtest/{job_id}/result",
    tag = "portfolio",
    params(
        ("job_id" = String, Path, description = "Backtest job ID"),
    ),
    responses(
        (status = 200, description = "Backtest result", body = crate::api::rest::state::BacktestResult),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn backtest_result(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let result = state.backtest_service.get_job_result(&job_id).await?
        .ok_or_else(|| ApiError::NotFound(format!("Backtest result for job '{}' not found", job_id)))?;

    Ok(Json(result))
}

/// List backtest jobs
#[utoipa::path(
    get,
    path = "/api/v1/portfolio/backtest",
    tag = "portfolio",
    params(
        ("status" = Option<crate::api::rest::state::BacktestStatus>, Query, description = "Filter by status"),
        PaginationParams,
    ),
    responses(
        (status = 200, description = "List of backtest jobs", body = Vec<crate::api::rest::state::BacktestJob>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_backtests(
    State(state): State<AppState>,
    Query(status): Query<Option<crate::api::rest::state::BacktestStatus>>,
    Query(pagination): Query<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let jobs = state.backtest_service.list_jobs(status, pagination.per_page as usize).await?;

    // Apply pagination
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(jobs.len());
    let paginated = jobs[start..end].to_vec();

    Ok(Json(json!({
        "items": paginated,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": jobs.len(),
    })))
}

/// Cancel a backtest job
#[utoipa::path(
    post,
    path = "/api/v1/portfolio/backtest/{job_id}/cancel",
    tag = "portfolio",
    params(
        ("job_id" = String, Path, description = "Backtest job ID"),
    ),
    responses(
        (status = 200, description = "Job cancelled", body = serde_json::Value),
        (status = 404, description = "Job not found"),
        (status = 409, description = "Job cannot be cancelled (already completed/failed)"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn cancel_backtest(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let mut jobs = state.backtest_service.jobs.write().await;
    let job = jobs.get_mut(&job_id)
        .ok_or_else(|| ApiError::NotFound(format!("Backtest job '{}' not found", job_id)))?;

    if matches!(job.status, crate::api::rest::state::BacktestStatus::Completed | crate::api::rest::state::BacktestStatus::Failed | crate::api::rest::state::BacktestStatus::Cancelled) {
        return Err(ApiError::Conflict(format!("Job '{}' cannot be cancelled (status: {:?})", job_id, job.status)));
    }

    job.status = crate::api::rest::state::BacktestStatus::Cancelled;
    job.updated_at = chrono::Utc::now();

    Ok(Json(json!({
        "job_id": job_id,
        "status": "cancelled",
        "message": "Backtest job cancelled successfully",
    })))
}

// Additional request/response types

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct RiskMetricsRequest {
    #[validate(length(min = 2))]
    pub weights: Vec<f64>,
    #[validate(length(min = 4))]
    pub covariance_matrix: Vec<f64>,
    #[validate(range(min = 2))]
    pub n_assets: usize,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct EfficientFrontierRequest {
    #[validate(length(min = 2))]
    pub expected_returns: Vec<f64>,
    #[validate(length(min = 4))]
    pub covariance_matrix: Vec<f64>,
    #[validate(range(min = 2))]
    pub n_assets: usize,
    #[validate(range(min = 2, max = 1000))]
    #[serde(default = "default_n_points")]
    pub n_points: usize,
    #[serde(default)]
    pub constraints: Option<crate::api::rest::validation::PortfolioConstraints>,
}

fn default_n_points() -> usize {
    50
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct EfficientFrontierResult {
    pub points: Vec<EfficientFrontierPoint>,
    pub n_points: usize,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct EfficientFrontierPoint {
    pub expected_return: f64,
    pub expected_risk: f64,
    pub weights: Vec<f64>,
    pub sharpe_ratio: f64,
}