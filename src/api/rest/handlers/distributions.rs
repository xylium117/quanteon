//! Distribution handlers for the REST API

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
use crate::api::rest::state::{AppState, DistributionService};
use crate::api::rest::validation::{
    DistributionFitRequest, DistributionParamsRequest, DistributionSampleRequest,
    PaginationParams, SortParams,
};

/// List available distributions
#[utoipa::path(
    get,
    path = "/api/v1/distributions",
    tag = "distributions",
    params(
        PaginationParams,
        SortParams,
    ),
    responses(
        (status = 200, description = "List of distributions", body = Vec<crate::api::rest::state::DistributionInfo>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_distributions(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
    Query(sort): Query<SortParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let distributions = state.distribution_service.list_distributions().await?;

    // Apply pagination
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(distributions.len());
    let paginated = distributions[start..end].to_vec();

    Ok(Json(json!({
        "items": paginated,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": distributions.len(),
    })))
}

/// Get a specific distribution by name
#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
    ),
    responses(
        (status = 200, description = "Distribution details", body = crate::api::rest::state::DistributionInfo),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_distribution(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let distribution = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    Ok(Json(distribution))
}

/// Create a new distribution instance (validate parameters)
#[utoipa::path(
    post,
    path = "/api/v1/distributions",
    tag = "distributions",
    request_body = DistributionParamsRequest,
    responses(
        (status = 201, description = "Distribution created", body = crate::api::rest::state::DistributionInfo),
        (status = 400, description = "Invalid parameters"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn create_distribution(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<DistributionParamsRequest>,
) -> ApiResult<impl IntoResponse> {
    // Validate the distribution exists and parameters are valid
    let dist_info = state.distribution_service.get_distribution(&payload.name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", payload.name)))?;

    // In a real implementation, this would create and store a distribution instance
    // For now, return the distribution info with the provided parameters
    Ok((
        axum::http::StatusCode::CREATED,
        Json(json!({
            "name": dist_info.name,
            "category": dist_info.category,
            "parameters": payload.parameters,
            "description": dist_info.description,
        }))
    ))
}

/// Fit a distribution to data
#[utoipa::path(
    post,
    path = "/api/v1/distributions/fit",
    tag = "distributions",
    request_body = DistributionFitRequest,
    responses(
        (status = 200, description = "Fit result", body = crate::api::rest::state::FitResult),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn fit_distribution(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<DistributionFitRequest>,
) -> ApiResult<impl IntoResponse> {
    let result = state.distribution_service
        .fit_distribution(&payload.data, &payload.candidates, payload.method)
        .await?;

    Ok(Json(result))
}

/// Generate samples from a distribution
#[utoipa::path(
    post,
    path = "/api/v1/distributions/{name}/sample",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
    ),
    request_body = DistributionSampleRequest,
    responses(
        (status = 200, description = "Generated samples", body = Vec<f64>),
        (status = 400, description = "Invalid parameters"),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn sample_distribution(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    _user: AuthenticatedUser,
    crate::api::rest::validation::ValidatedJson(payload): crate::api::rest::validation::ValidatedJson<DistributionSampleRequest>,
) -> ApiResult<impl IntoResponse> {
    // Get distribution info to validate it exists
    let _dist_info = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    let samples = state.distribution_service
        .sample(&name, &serde_json::json!({}), payload.n, payload.seed)
        .await?;

    Ok(Json(samples))
}

/// Calculate PDF for a distribution
#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}/pdf",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
        ("x" = f64, Query, description = "Value to evaluate PDF at"),
        ("parameters" = String, Query, description = "JSON-encoded distribution parameters"),
    ),
    responses(
        (status = 200, description = "PDF value", body = f64),
        (status = 400, description = "Invalid parameters"),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn distribution_pdf(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Query(params): Query<PdfQueryParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let _dist_info = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    let parameters: serde_json::Value = serde_json::from_str(&params.parameters)
        .map_err(|e| ApiError::BadRequest(format!("Invalid parameters JSON: {}", e)))?;

    let pdf = state.distribution_service.pdf(&name, &parameters, params.x).await?;

    Ok(Json(json!({ "pdf": pdf })))
}

/// Calculate CDF for a distribution
#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}/cdf",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
        ("x" = f64, Query, description = "Value to evaluate CDF at"),
        ("parameters" = String, Query, description = "JSON-encoded distribution parameters"),
    ),
    responses(
        (status = 200, description = "CDF value", body = f64),
        (status = 400, description = "Invalid parameters"),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn distribution_cdf(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Query(params): Query<PdfQueryParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let _dist_info = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    let parameters: serde_json::Value = serde_json::from_str(&params.parameters)
        .map_err(|e| ApiError::BadRequest(format!("Invalid parameters JSON: {}", e)))?;

    let cdf = state.distribution_service.cdf(&name, &parameters, params.x).await?;

    Ok(Json(json!({ "cdf": cdf })))
}

/// Calculate quantile for a distribution
#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}/quantile",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
        ("p" = f64, Query, description = "Probability (0-1)"),
        ("parameters" = String, Query, description = "JSON-encoded distribution parameters"),
    ),
    responses(
        (status = 200, description = "Quantile value", body = f64),
        (status = 400, description = "Invalid parameters"),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn distribution_quantile(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Query(params): Query<QuantileQueryParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let _dist_info = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    if !(0.0..=1.0).contains(&params.p) {
        return Err(ApiError::BadRequest("Probability p must be in [0, 1]".to_string()));
    }

    let parameters: serde_json::Value = serde_json::from_str(&params.parameters)
        .map_err(|e| ApiError::BadRequest(format!("Invalid parameters JSON: {}", e)))?;

    let quantile = state.distribution_service.quantile(&name, &parameters, params.p).await?;

    Ok(Json(json!({ "quantile": quantile })))
}

/// Stream samples via Server-Sent Events (for large sample requests)
#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}/sample/stream",
    tag = "distributions",
    params(
        ("name" = String, Path, description = "Distribution name"),
        ("n" = usize, Query, description = "Total samples to generate"),
        ("chunk_size" = usize, Query, description = "Samples per chunk"),
        ("parameters" = String, Query, description = "JSON-encoded distribution parameters"),
        ("seed" = Option<u64>, Query, description = "Random seed"),
    ),
    responses(
        (status = 200, description = "Stream of sample chunks", content_type = "text/event-stream"),
        (status = 400, description = "Invalid parameters"),
        (status = 404, description = "Distribution not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn sample_distribution_stream(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Query(params): Query<SampleStreamParams>,
    _user: AuthenticatedUser,
) -> ApiResult<Response> {
    let _dist_info = state.distribution_service.get_distribution(&name).await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;

    let parameters: serde_json::Value = serde_json::from_str(&params.parameters)
        .map_err(|e| ApiError::BadRequest(format!("Invalid parameters JSON: {}", e)))?;

    let chunk_size = params.chunk_size.min(10000).max(1);
    let total_chunks = (params.n + chunk_size - 1) / chunk_size;

    let (tx, rx) = mpsc::channel(100);

    tokio::spawn(async move {
        for chunk_idx in 0..total_chunks {
            let current_chunk_size = chunk_size.min(params.n - chunk_idx * chunk_size);

            // Generate samples for this chunk
            let samples = match state.distribution_service
                .sample(&name, &parameters, current_chunk_size, params.seed.map(|s| s + chunk_idx as u64))
                .await
            {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Err(e)).await;
                    break;
                }
            };

            let chunk = SampleChunk {
                chunk_index: chunk_idx,
                total_chunks,
                samples,
            };

            if tx.send(Ok(chunk)).await.is_err() {
                break; // Client disconnected
            }

            // Small delay to prevent overwhelming the client
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }
    });

    let stream = ReceiverStream::new(rx).map(|result| {
        match result {
            Ok(chunk) => Event::default()
                .event("chunk")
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

// Query parameter structs

#[derive(Debug, serde::Deserialize)]
pub struct PdfQueryParams {
    pub x: f64,
    pub parameters: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct QuantileQueryParams {
    pub p: f64,
    pub parameters: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct SampleStreamParams {
    pub n: usize,
    #[serde(default = "default_chunk_size")]
    pub chunk_size: usize,
    pub parameters: String,
    pub seed: Option<u64>,
}

fn default_chunk_size() -> usize {
    1000
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct SampleChunk {
    pub chunk_index: usize,
    pub total_chunks: usize,
    pub samples: Vec<f64>,
}