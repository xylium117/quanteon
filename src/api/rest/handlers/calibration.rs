//! Calibration REST handlers delegating to `CalibrationService`.

use crate::api::rest::error::ApiResult;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{CalibrationJobRequest, ValidatedJson};
use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/models", get(list_calibration_models))
        .route("/estimate", post(submit_calibration))
}

#[utoipa::path(
    post,
    path = "/api/v1/calibration/estimate",
    tag = "calibration",
    request_body = CalibrationJobRequest,
    responses((status = 202, description = "Calibration job submitted", body = crate::services::calibration::CalibrationJobResponse)),
    security(("bearer_auth" = []))
)]
pub async fn submit_calibration(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    ValidatedJson(payload): ValidatedJson<CalibrationJobRequest>,
) -> ApiResult<impl IntoResponse> {
    let res = state.services.calibration.submit_job(payload).await?;
    Ok((StatusCode::ACCEPTED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/calibration/models",
    tag = "calibration",
    responses((status = 200, description = "Available calibration models")),
    security(("bearer_auth" = []))
)]
pub async fn list_calibration_models(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    Ok(Json(state.services.calibration.list_models()))
}
