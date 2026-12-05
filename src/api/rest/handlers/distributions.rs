//! Distribution REST handlers delegating to `DistributionService`.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{
    DistributionFitRequest, DistributionParamsRequest, DistributionSampleRequest, PaginationParams,
    ValidatedJson, ValidatedQuery,
};
use axum::{
    extract::{Path, State},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct EvalPointRequest {
    pub parameters: serde_json::Value,
    pub x: f64,
}

#[derive(Debug, Deserialize)]
pub struct QuantileRequest {
    pub parameters: serde_json::Value,
    pub p: f64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_distributions))
        .route("/fit", post(fit_distribution))
        .route("/{name}", get(get_distribution))
        .route("/{name}/sample", post(sample_distribution))
        .route("/{name}/pdf", post(distribution_pdf))
        .route("/{name}/cdf", post(distribution_cdf))
        .route("/{name}/quantile", post(distribution_quantile))
        .route("/validate", post(validate_distribution))
}

#[utoipa::path(
    get,
    path = "/api/v1/distributions",
    tag = "distributions",
    responses((status = 200, description = "List of distributions")),
    security(("bearer_auth" = []))
)]
pub async fn list_distributions(
    State(state): State<AppState>,
    ValidatedQuery(pagination): ValidatedQuery<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let all = state.services.distributions.list_distributions().await?;
    let total = all.len();
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(total);
    let items = if start < total { &all[start..end] } else { &[] };

    Ok(Json(json!({
        "items": items,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": total,
    })))
}

#[utoipa::path(
    get,
    path = "/api/v1/distributions/{name}",
    tag = "distributions",
    params(("name" = String, Path, description = "Distribution name")),
    responses((status = 200, description = "Distribution details"), (status = 404, description = "Not found")),
    security(("bearer_auth" = []))
)]
pub async fn get_distribution(
    State(state): State<AppState>,
    Path(name): Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let dist = state
        .services
        .distributions
        .get_distribution(&name)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("Distribution '{}' not found", name)))?;
    Ok(Json(dist))
}

pub async fn validate_distribution(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<DistributionParamsRequest>,
) -> ApiResult<impl IntoResponse> {
    let _ = state
        .services
        .distributions
        .pdf(&payload.name, &payload.parameters, 0.0)
        .await?;
    Ok(Json(json!({ "valid": true, "name": payload.name })))
}

#[utoipa::path(
    post,
    path = "/api/v1/distributions/fit",
    tag = "distributions",
    request_body = DistributionFitRequest,
    responses((status = 200, description = "Fit result", body = crate::services::distributions::FitResult)),
    security(("bearer_auth" = []))
)]
pub async fn fit_distribution(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<DistributionFitRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state
        .services
        .distributions
        .fit_distribution(&payload.data, &payload.candidates, payload.method)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/distributions/{name}/sample",
    tag = "distributions",
    params(("name" = String, Path, description = "Distribution name")),
    request_body = DistributionSampleRequest,
    responses((status = 200, description = "Generated samples")),
    security(("bearer_auth" = []))
)]
pub async fn sample_distribution(
    State(state): State<AppState>,
    Path(name): Path<String>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<DistributionSampleRequest>,
) -> ApiResult<impl IntoResponse> {
    let samples = state
        .services
        .distributions
        .sample(&name, &payload.parameters, payload.n, payload.seed)
        .await?;
    Ok(Json(
        json!({ "distribution": name, "n": samples.len(), "samples": samples }),
    ))
}

pub async fn distribution_pdf(
    State(state): State<AppState>,
    Path(name): Path<String>,
    _user: AuthenticatedUser,
    Json(payload): Json<EvalPointRequest>,
) -> ApiResult<impl IntoResponse> {
    let value = state
        .services
        .distributions
        .pdf(&name, &payload.parameters, payload.x)
        .await?;
    Ok(Json(json!({ "x": payload.x, "pdf": value })))
}

pub async fn distribution_cdf(
    State(state): State<AppState>,
    Path(name): Path<String>,
    _user: AuthenticatedUser,
    Json(payload): Json<EvalPointRequest>,
) -> ApiResult<impl IntoResponse> {
    let value = state
        .services
        .distributions
        .cdf(&name, &payload.parameters, payload.x)
        .await?;
    Ok(Json(json!({ "x": payload.x, "cdf": value })))
}

pub async fn distribution_quantile(
    State(state): State<AppState>,
    Path(name): Path<String>,
    _user: AuthenticatedUser,
    Json(payload): Json<QuantileRequest>,
) -> ApiResult<impl IntoResponse> {
    let value = state
        .services
        .distributions
        .quantile(&name, &payload.parameters, payload.p)
        .await?;
    Ok(Json(json!({ "p": payload.p, "quantile": value })))
}
