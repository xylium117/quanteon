//! Unified background job REST handlers (status, listing, cancellation).

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ListJobsQuery {
    pub kind: Option<String>,
    pub limit: Option<usize>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_jobs))
        .route("/{job_id}", get(get_job).delete(cancel_job))
}

pub async fn list_jobs(
    State(state): State<AppState>,
    Query(query): Query<ListJobsQuery>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let jobs = state.services.jobs.list(
        query.kind.as_deref(),
        None,
        query.limit.unwrap_or(50).min(200),
    );
    Ok(Json(jobs))
}

pub async fn get_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let job = state
        .services
        .jobs
        .get(&job_id)
        .ok_or_else(|| ApiError::NotFound(format!("Job '{}' not found", job_id)))?;
    Ok(Json(job))
}

pub async fn cancel_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    if state.services.jobs.cancel(&job_id) {
        Ok(Json(
            serde_json::json!({ "job_id": job_id, "cancelled": true }),
        ))
    } else {
        Err(ApiError::NotFound(format!(
            "Running job '{}' not found",
            job_id
        )))
    }
}
