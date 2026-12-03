//! Compute REST handlers delegating to `ComputeService`.

use crate::api::rest::error::ApiResult;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{
    AnalyticalPricingRequest, GreeksRequest, MonteCarloRequest, ValidatedJson,
};
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use serde_json::json;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/monte-carlo", post(monte_carlo))
        .route("/price", post(analytical_price))
        .route("/greeks", post(greeks))
}

#[utoipa::path(
    post,
    path = "/api/v1/compute/monte-carlo",
    tag = "compute",
    request_body = MonteCarloRequest,
    responses(
        (status = 200, description = "Monte Carlo result", body = crate::services::compute::MonteCarloResult),
        (status = 202, description = "Async Monte Carlo job submitted"),
    ),
    security(("bearer_auth" = []))
)]
pub async fn monte_carlo(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<MonteCarloRequest>,
) -> ApiResult<impl IntoResponse> {
    if payload.stream || payload.n_paths > 10_000 {
        let job_id = state.services.compute.submit_monte_carlo_job(payload);
        return Ok((
            StatusCode::ACCEPTED,
            Json(json!({
                "job_id": job_id,
                "status": "pending",
                "status_url": format!("/api/v1/jobs/{}", job_id),
                "ws_url": format!("/ws/jobs/{}", job_id),
            })),
        )
            .into_response());
    }

    let result = state.services.compute.monte_carlo(payload).await?;
    Ok(Json(result).into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/compute/price",
    tag = "compute",
    request_body = AnalyticalPricingRequest,
    responses((status = 200, description = "Option price", body = crate::services::compute::PricingResult)),
    security(("bearer_auth" = []))
)]
pub async fn analytical_price(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<AnalyticalPricingRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.compute.analytical_price(payload).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/compute/greeks",
    tag = "compute",
    request_body = GreeksRequest,
    responses((status = 200, description = "Option Greeks", body = crate::services::compute::GreeksResult)),
    security(("bearer_auth" = []))
)]
pub async fn greeks(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<GreeksRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.compute.greeks(payload).await?;
    Ok(Json(res))
}
