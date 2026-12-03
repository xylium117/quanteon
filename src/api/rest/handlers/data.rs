//! Market data REST handlers delegating to `DataService`.

use crate::api::rest::error::ApiResult;
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::AppState;
use crate::api::rest::validation::{BarsRequest, SymbolSearchRequest, ValidatedQuery};
use axum::{
    extract::State,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct TicksRequest {
    pub symbols: Vec<String>,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/bars", get(get_bars))
        .route("/ticks", post(get_ticks))
        .route("/symbols", get(search_symbols))
        .route("/providers/status", get(provider_status))
}

#[utoipa::path(
    get,
    path = "/api/v1/data/bars",
    tag = "data",
    responses((status = 200, description = "Historical bars", body = Vec<crate::services::data::BarData>)),
    security(("bearer_auth" = []))
)]
pub async fn get_bars(
    State(state): State<AppState>,
    ValidatedQuery(query): ValidatedQuery<BarsRequest>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let bars = state.services.data.get_bars(query).await?;
    Ok(Json(bars))
}

pub async fn get_ticks(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
    Json(payload): Json<TicksRequest>,
) -> ApiResult<impl IntoResponse> {
    let end = payload.end.unwrap_or_else(Utc::now);
    let start = payload
        .start
        .unwrap_or_else(|| end - chrono::Duration::hours(1));
    let ticks = state
        .services
        .data
        .get_ticks(payload.symbols, start, end)
        .await?;
    Ok(Json(ticks))
}

#[utoipa::path(
    get,
    path = "/api/v1/data/symbols",
    tag = "data",
    responses((status = 200, description = "Matching symbols", body = Vec<crate::services::data::SymbolInfo>)),
    security(("bearer_auth" = []))
)]
pub async fn search_symbols(
    State(state): State<AppState>,
    ValidatedQuery(query): ValidatedQuery<SymbolSearchRequest>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let results = state.services.data.search_symbols(query).await?;
    Ok(Json(results))
}

#[utoipa::path(
    get,
    path = "/api/v1/data/providers/status",
    tag = "data",
    responses((status = 200, description = "Provider status", body = crate::services::data::ProviderStatus)),
    security(("bearer_auth" = []))
)]
pub async fn provider_status(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let status = state.services.data.get_provider_status().await?;
    Ok(Json(status))
}
