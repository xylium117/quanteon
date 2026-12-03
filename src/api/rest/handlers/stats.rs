//! Statistics REST handlers delegating to `StatisticsService`.

use crate::api::rest::error::ApiResult;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use axum::{extract::State, response::IntoResponse, routing::post, Json, Router};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct DescriptiveRequest {
    pub data: Vec<f64>,
}

#[derive(Debug, Deserialize)]
pub struct CorrelationRequest {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/descriptive", post(descriptive))
        .route("/correlation", post(correlation))
}

pub async fn descriptive(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<DescriptiveRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.statistics.descriptive(&payload.data).await?;
    Ok(Json(res))
}

pub async fn correlation(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<CorrelationRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state
        .services
        .statistics
        .correlation(&payload.x, &payload.y)
        .await?;
    Ok(Json(res))
}
