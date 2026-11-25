//! Model calibration handlers for the REST API
//!
//! Submit job, poll status, get results, diagnostics

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::json;
use utoipa::OpenApi;

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::{AppState, CalibrationService};
use crate::api::rest::validation::{CalibrationJobRequest, PaginationParams};

/// Submit a calibration job
#[utoipa::path(
    post,
    path = "/api/v1/calibration/jobs",
    tag = "calibration",
    request_body = CalibrationJobRequest,
    responses(
        (status = 202, description = "Calibration job submitted", body = crate::api::rest::state::CalibrationJobResponse),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn submit_calibration(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<CalibrationJobRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate market_data is present
    if payload.market_data.is_null() {
        return Err(ApiError::BadRequest("market_data is required".to_string()));
    }

    // Validate method-specific options
    match payload.method {
        crate::api::rest::validation::CalibrationMethod::MCMC | crate::api::rest::validation::CalibrationMethod::Bayesian => {
            if payload.options.mcmc_samples < 100 {
                return Err(ApiError::BadRequest("MCMC requires at least 100 samples".to_string()));
            }
            if payload.options.chains < 1 {
                return Err(ApiError::BadRequest("MCMC requires at least 1 chain".to_string()));
            }
        }
        _ => {}
    }

    let result = state.calibration_service.submit_job(payload).await?;

    Ok((
        axum::http::StatusCode::ACCEPTED,
        Json(result),
    ))
}

/// Get calibration job status
#[utoipa::path(
    get,
    path = "/api/v1/calibration/jobs/{job_id}/status",
    tag = "calibration",
    params(
        ("job_id" = String, Path, description = "Calibration job ID"),
    ),
    responses(
        (status = 200, description = "Job status", body = crate::api::rest::state::CalibrationJob),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn calibration_status(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let job = state.calibration_service.get_job_status(&job_id).await?
        .ok_or_else(|| ApiError::NotFound(format!("Calibration job '{}' not found", job_id)))?;

    Ok(Json(job))
}

/// Get calibration job result
#[utoipa::path(
    get,
    path = "/api/v1/calibration/jobs/{job_id}/result",
    tag = "calibration",
    params(
        ("job_id" = String, Path, description = "Calibration job ID"),
    ),
    responses(
        (status = 200, description = "Calibration result", body = crate::api::rest::state::CalibrationResult),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn calibration_result(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let result = state.calibration_service.get_job_result(&job_id).await?
        .ok_or_else(|| ApiError::NotFound(format!("Calibration result for job '{}' not found", job_id)))?;

    Ok(Json(result))
}

/// Get calibration diagnostics
#[utoipa::path(
    get,
    path = "/api/v1/calibration/jobs/{job_id}/diagnostics",
    tag = "calibration",
    params(
        ("job_id" = String, Path, description = "Calibration job ID"),
    ),
    responses(
        (status = 200, description = "Calibration diagnostics", body = crate::api::rest::state::CalibrationDiagnostics),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn calibration_diagnostics(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let result = state.calibration_service.get_job_result(&job_id).await?
        .ok_or_else(|| ApiError::NotFound(format!("Calibration result for job '{}' not found", job_id)))?;

    Ok(Json(result.diagnostics))
}

/// List calibration jobs
#[utoipa::path(
    get,
    path = "/api/v1/calibration/jobs",
    tag = "calibration",
    params(
        ("status" = Option<crate::api::rest::state::CalibrationStatus>, Query, description = "Filter by status"),
        PaginationParams,
    ),
    responses(
        (status = 200, description = "List of calibration jobs", body = Vec<crate::api::rest::state::CalibrationJob>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_calibrations(
    State(state): State<AppState>,
    Query(status): Query<Option<crate::api::rest::state::CalibrationStatus>>,
    Query(pagination): Query<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let jobs = state.calibration_service.list_jobs(status, pagination.per_page as usize).await?;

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

/// Cancel a calibration job
#[utoipa::path(
    post,
    path = "/api/v1/calibration/jobs/{job_id}/cancel",
    tag = "calibration",
    params(
        ("job_id" = String, Path, description = "Calibration job ID"),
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
pub async fn cancel_calibration(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let mut jobs = state.calibration_service.jobs.write().await;
    let job = jobs.get_mut(&job_id)
        .ok_or_else(|| ApiError::NotFound(format!("Calibration job '{}' not found", job_id)))?;

    if matches!(job.status, crate::api::rest::state::CalibrationStatus::Completed | crate::api::rest::state::CalibrationStatus::Failed | crate::api::rest::state::CalibrationStatus::Cancelled) {
        return Err(ApiError::Conflict(format!("Job '{}' cannot be cancelled (status: {:?})", job_id, job.status)));
    }

    job.status = crate::api::rest::state::CalibrationStatus::Cancelled;
    job.updated_at = chrono::Utc::now();

    Ok(Json(json!({
        "job_id": job_id,
        "status": "cancelled",
        "message": "Calibration job cancelled successfully",
    })))
}

/// Get available models for calibration
#[utoipa::path(
    get,
    path = "/api/v1/calibration/models",
    tag = "calibration",
    responses(
        (status = 200, description = "Available models", body = Vec<CalibrationModelInfo>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_calibration_models(
    _state: State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Placeholder
    Ok(Json(json!([
        {
            "name": "Heston",
            "type": "stochastic_volatility",
            "parameters": ["kappa", "theta", "sigma", "rho", "v0"],
            "description": "Heston stochastic volatility model"
        },
        {
            "name": "SABR",
            "type": "stochastic_volatility",
            "parameters": ["alpha", "beta", "rho", "nu"],
            "description": "SABR stochastic volatility model"
        },
        {
            "name": "Bates",
            "type": "stochastic_volatility_jumps",
            "parameters": ["kappa", "theta", "sigma", "rho", "v0", "lambda", "mu_j", "sigma_j"],
            "description": "Bates model (Heston with jumps)"
        },
        {
            "name": "VG",
            "type": "pure_jump",
            "parameters": ["theta", "sigma", "nu"],
            "description": "Variance Gamma model"
        },
        {
            "name": "BlackScholes",
            "type": "constant_volatility",
            "parameters": ["volatility"],
            "description": "Black-Scholes constant volatility model"
        }
    ])))
}

/// Validate calibration input (dry run)
#[utoipa::path(
    post,
    path = "/api/v1/calibration/validate",
    tag = "calibration",
    request_body = CalibrationJobRequest,
    responses(
        (status = 200, description = "Validation result", body = ValidationResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn validate_calibration(
    _state: State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<CalibrationJobRequest>,
) -> ApiResult<impl IntoResponse> {
    // Perform validation without submitting job
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    // Check market data structure
    if payload.market_data.is_null() {
        errors.push("market_data is required".to_string());
    } else if let Some(obj) = payload.market_data.as_object() {
        if obj.is_empty() {
            warnings.push("market_data object is empty".to_string());
        }
    }

    // Check initial params match model
    if let Some(ref initial) = payload.initial_params {
        if !initial.is_object() {
            errors.push("initial_params must be an object".to_string());
        }
    }

    // Check options
    if payload.options.tolerance <= 0.0 {
        errors.push("tolerance must be positive".to_string());
    }
    if payload.options.max_iter == 0 {
        errors.push("max_iter must be positive".to_string());
    }

    Ok(Json(ValidationResult {
        valid: errors.is_empty(),
        errors,
        warnings,
    }))
}

// Response types

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct CalibrationModelInfo {
    pub name: String,
    pub r#type: String,
    pub parameters: Vec<String>,
    pub description: String,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}