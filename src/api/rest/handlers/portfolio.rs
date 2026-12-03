//! Portfolio optimization, risk, and backtest REST handlers.

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{
    BacktestSubmitRequest, PortfolioOptimizeRequest, ValidatedJson,
};
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RiskMetricsRequest {
    pub weights: Vec<f64>,
    pub covariance_matrix: Vec<f64>,
    pub n_assets: usize,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/optimize", post(optimize_portfolio))
        .route("/risk", post(risk_metrics))
        .route("/backtest", post(submit_backtest))
}

#[utoipa::path(
    post,
    path = "/api/v1/portfolio/optimize",
    tag = "portfolio",
    request_body = PortfolioOptimizeRequest,
    responses((status = 200, description = "Optimization result", body = crate::services::portfolio::OptimizationResult)),
    security(("bearer_auth" = []))
)]
pub async fn optimize_portfolio(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<PortfolioOptimizeRequest>,
) -> ApiResult<impl IntoResponse> {
    if payload.covariance_matrix.len() != payload.n_assets * payload.n_assets {
        return Err(ApiError::BadRequest(
            "Covariance matrix length must equal n_assets * n_assets".to_string(),
        ));
    }
    if payload.expected_returns.len() != payload.n_assets {
        return Err(ApiError::BadRequest(
            "Expected returns length must equal n_assets".to_string(),
        ));
    }
    let res = state.services.portfolio.optimize(payload).await?;
    Ok(Json(res))
}

pub async fn risk_metrics(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<RiskMetricsRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state
        .services
        .portfolio
        .risk_metrics(payload.weights, payload.covariance_matrix, payload.n_assets)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/portfolio/backtest",
    tag = "portfolio",
    request_body = BacktestSubmitRequest,
    responses((status = 202, description = "Backtest submitted", body = crate::services::portfolio::BacktestJobResponse)),
    security(("bearer_auth" = []))
)]
pub async fn submit_backtest(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<BacktestSubmitRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.backtest.submit_backtest(payload).await?;
    Ok((StatusCode::ACCEPTED, Json(res)))
}
