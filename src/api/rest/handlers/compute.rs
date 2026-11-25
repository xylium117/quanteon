//! Compute handlers for the REST API
//!
//! Monte Carlo simulations (async, streaming), analytical pricing, Greeks

use axum::{
    extract::{Query, State},
    response::{IntoResponse, Response, Sse, sse::Event},
    Json,
};
use futures::StreamExt;
use serde_json::json;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use utoipa::OpenApi;

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::{AppState, ComputeService};
use crate::api::rest::validation::{
    AnalyticalPricingRequest, GreeksRequest, MonteCarloRequest, PaginationParams,
};

/// Run Monte Carlo simulation
#[utoipa::path(
    post,
    path = "/api/v1/compute/monte-carlo",
    tag = "compute",
    request_body = MonteCarloRequest,
    responses(
        (status = 200, description = "Monte Carlo result", body = crate::api::rest::state::MonteCarloResult),
        (status = 202, description = "Simulation started (async)", body = crate::api::rest::state::AsyncJobResponse),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn monte_carlo(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<MonteCarloRequest>,
) -> ApiResult<impl IntoResponse> {
    if payload.stream {
        // Return async job response for streaming
        return monte_carlo_async(state, payload).await;
    }

    let result = state.compute_service.monte_carlo(payload).await?;

    Ok(Json(result))
}

/// Start async Monte Carlo job
async fn monte_carlo_async(
    state: AppState,
    payload: MonteCarloRequest,
) -> ApiResult<impl IntoResponse> {
    let job_id = uuid::Uuid::now_v7().to_string();

    // In a real implementation, this would spawn a background task
    // and store job status in Redis/database

    Ok((
        axum::http::StatusCode::ACCEPTED,
        Json(json!({
            "job_id": job_id,
            "status": "running",
            "message": "Monte Carlo simulation started",
            "poll_url": format!("/api/v1/compute/monte-carlo/{}/status", job_id),
            "stream_url": format!("/api/v1/compute/monte-carlo/{}/stream", job_id),
        }))
    ))
}

/// Get Monte Carlo job status
#[utoipa::path(
    get,
    path = "/api/v1/compute/monte-carlo/{job_id}/status",
    tag = "compute",
    params(
        ("job_id" = String, Path, description = "Job ID"),
    ),
    responses(
        (status = 200, description = "Job status", body = crate::api::rest::state::AsyncJobStatus),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn monte_carlo_status(
    State(_state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Placeholder - would check job status from storage
    Ok(Json(json!({
        "job_id": job_id,
        "status": "completed",
        "progress": 1.0,
        "result_url": format!("/api/v1/compute/monte-carlo/{}/result", job_id),
    })))
}

/// Stream Monte Carlo results via Server-Sent Events
#[utoipa::path(
    get,
    path = "/api/v1/compute/monte-carlo/{job_id}/stream",
    tag = "compute",
    params(
        ("job_id" = String, Path, description = "Job ID"),
    ),
    responses(
        (status = 200, description = "Stream of Monte Carlo chunks", content_type = "text/event-stream"),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn monte_carlo_stream(
    State(state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<Response> {
    // For demo, create a new request from the job_id
    // In real implementation, would retrieve the original request from storage
    let request = MonteCarloRequest {
        n_paths: 1000,
        n_steps: 252,
        initial_value: 100.0,
        drift: 0.05,
        volatility: 0.2,
        time_horizon: 1.0,
        seed: Some(42),
        stream: true,
    };

    let rx = state.compute_service.monte_carlo_stream(request).await?;

    let stream = ReceiverStream::new(rx).map(|result| {
        match result {
            Ok(chunk) => Event::default()
                .event("path")
                .json_data(chunk)
                .unwrap_or_else(|e| Event::default().event("error").data(e.to_string())),
            Err(e) => Event::default().event("error").data(e.to_string()),
        }
    });

    Ok(Sse::new(stream)
        .keep_alive(axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("keep-alive"))
        .into_response())
}

/// Get Monte Carlo job result
#[utoipa::path(
    get,
    path = "/api/v1/compute/monte-carlo/{job_id}/result",
    tag = "compute",
    params(
        ("job_id" = String, Path, description = "Job ID"),
    ),
    responses(
        (status = 200, description = "Monte Carlo result", body = crate::api::rest::state::MonteCarloResult),
        (status = 404, description = "Job not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn monte_carlo_result(
    State(_state): State<AppState>,
    axum::extract::Path(job_id): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Placeholder - would retrieve result from storage
    Ok(Json(json!({
        "job_id": job_id,
        "paths": [],
        "statistics": {
            "mean": 105.0,
            "std_dev": 15.0,
            "min": 70.0,
            "max": 140.0,
            "percentiles": [
                {"percentile": 0.05, "value": 80.0},
                {"percentile": 0.25, "value": 95.0},
                {"percentile": 0.50, "value": 104.0},
                {"percentile": 0.75, "value": 115.0},
                {"percentile": 0.95, "value": 130.0},
            ]
        }
    })))
}

/// Analytical option pricing
#[utoipa::path(
    post,
    path = "/api/v1/compute/price",
    tag = "compute",
    request_body = AnalyticalPricingRequest,
    responses(
        (status = 200, description = "Option price", body = crate::api::rest::state::PricingResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn analytical_price(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<AnalyticalPricingRequest>,
) -> ApiResult<impl IntoResponse> {
    let result = state.compute_service.analytical_price(payload).await?;

    Ok(Json(result))
}

/// Calculate Greeks
#[utoipa::path(
    post,
    path = "/api/v1/compute/greeks",
    tag = "compute",
    request_body = GreeksRequest,
    responses(
        (status = 200, description = "Greeks values", body = crate::api::rest::state::GreeksResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn greeks(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<GreeksRequest>,
) -> ApiResult<impl IntoResponse> {
    let result = state.compute_service.greeks(payload).await?;

    Ok(Json(result))
}

/// Batch pricing (multiple options)
#[utoipa::path(
    post,
    path = "/api/v1/compute/price/batch",
    tag = "compute",
    request_body = Vec<AnalyticalPricingRequest>,
    responses(
        (status = 200, description = "Batch pricing results", body = Vec<crate::api::rest::state::PricingResult>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 413, description = "Batch too large"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn batch_price(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<Vec<AnalyticalPricingRequest>>,
) -> ApiResult<impl IntoResponse> {
    if payload.len() > 1000 {
        return Err(ApiError::BadRequest("Batch size cannot exceed 1000".to_string()));
    }

    let mut results = Vec::with_capacity(payload.len());
    for request in payload {
        let result = state.compute_service.analytical_price(request).await?;
        results.push(result);
    }

    Ok(Json(results))
}

/// Batch Greeks calculation
#[utoipa::path(
    post,
    path = "/api/v1/compute/greeks/batch",
    tag = "compute",
    request_body = Vec<GreeksRequest>,
    responses(
        (status = 200, description = "Batch Greeks results", body = Vec<crate::api::rest::state::GreeksResult>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 413, description = "Batch too large"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn batch_greeks(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<Vec<GreeksRequest>>,
) -> ApiResult<impl IntoResponse> {
    if payload.len() > 1000 {
        return Err(ApiError::BadRequest("Batch size cannot exceed 1000".to_string()));
    }

    let mut results = Vec::with_capacity(payload.len());
    for request in payload {
        let result = state.compute_service.greeks(request).await?;
        results.push(result);
    }

    Ok(Json(results))
}

/// Implied volatility calculation
#[utoipa::path(
    post,
    path = "/api/v1/compute/implied-volatility",
    tag = "compute",
    request_body = ImpliedVolatilityRequest,
    responses(
        (status = 200, description = "Implied volatility", body = ImpliedVolatilityResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn implied_volatility(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<ImpliedVolatilityRequest>,
) -> ApiResult<impl IntoResponse> {
    // Placeholder - would use root-finding to compute implied vol
    let result = ImpliedVolatilityResult {
        implied_volatility: 0.25,
        iterations: 10,
        converged: true,
    };

    Ok(Json(result))
}

/// Volatility surface interpolation
#[utoipa::path(
    post,
    path = "/api/v1/compute/vol-surface",
    tag = "compute",
    request_body = VolSurfaceRequest,
    responses(
        (status = 200, description = "Volatility surface", body = VolSurfaceResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn vol_surface(
    State(_state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<VolSurfaceRequest>,
) -> ApiResult<impl IntoResponse> {
    // Placeholder
    let result = VolSurfaceResult {
        surface: payload.market_data,
        interpolation_method: payload.method,
    };

    Ok(Json(result))
}

// Additional request/response types

#[derive(Debug, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct ImpliedVolatilityRequest {
    pub option_type: crate::api::rest::validation::OptionType,
    #[validate(range(min = 0.0))]
    pub spot: f64,
    #[validate(range(min = 0.0))]
    pub strike: f64,
    #[validate(range(min = 0.0))]
    pub time_to_expiry: f64,
    pub risk_free_rate: f64,
    #[validate(range(min = 0.0))]
    pub market_price: f64,
    #[serde(default)]
    pub dividend_yield: f64,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ImpliedVolatilityResult {
    pub implied_volatility: f64,
    pub iterations: usize,
    pub converged: bool,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema)]
pub struct VolSurfaceRequest {
    #[schema(value_type = Object)]
    pub market_data: serde_json::Value,
    #[serde(default = "default_vol_method")]
    pub method: VolSurfaceMethod,
}

fn default_vol_method() -> VolSurfaceMethod {
    VolSurfaceMethod::Svi
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum VolSurfaceMethod {
    Svi,
    Spline,
    Polynomial,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct VolSurfaceResult {
    #[schema(value_type = Object)]
    pub surface: serde_json::Value,
    pub interpolation_method: VolSurfaceMethod,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AsyncJobResponse {
    pub job_id: String,
    pub status: String,
    pub message: String,
    pub poll_url: String,
    pub stream_url: String,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AsyncJobStatus {
    pub job_id: String,
    pub status: String,
    pub progress: f64,
    pub result_url: Option<String>,
}