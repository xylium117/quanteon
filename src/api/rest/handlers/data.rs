//! Market data handlers for the REST API
//!
//! Bars, ticks, symbols search, provider status

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::json;
use utoipa::OpenApi;

use crate::api::rest::error::{ApiError, ApiResult};
use crate::api::rest::middleware::AuthenticatedUser;
use crate::api::rest::state::{AppState, DataService};
use crate::api::rest::validation::{
    BarsRequest, PaginationParams, SymbolSearchRequest, TimeRangeParams,
};

/// Get historical bars (OHLCV)
#[utoipa::path(
    get,
    path = "/api/v1/data/bars",
    tag = "data",
    params(
        BarsRequest,
        PaginationParams,
    ),
    responses(
        (status = 200, description = "Historical bars", body = Vec<crate::api::rest::state::BarData>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_bars(
    State(state): State<AppState>,
    Query(params): Query<BarsRequest>,
    Query(pagination): Query<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Validate time range
    if params.start >= params.end {
        return Err(ApiError::BadRequest("Start time must be before end time".to_string()));
    }

    let bars = state.data_service.get_bars(params).await?;

    // Apply pagination
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(bars.len());
    let paginated = bars[start..end].to_vec();

    Ok(Json(json!({
        "items": paginated,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": bars.len(),
    })))
}

/// Stream bars via Server-Sent Events (for large datasets)
#[utoipa::path(
    get,
    path = "/api/v1/data/bars/stream",
    tag = "data",
    params(
        BarsRequest,
    ),
    responses(
        (status = 200, description = "Stream of bar chunks", content_type = "text/event-stream"),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_bars_stream(
    State(state): State<AppState>,
    Query(params): Query<BarsRequest>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    if params.start >= params.end {
        return Err(ApiError::BadRequest("Start time must be before end time".to_string()));
    }

    let bars = state.data_service.get_bars(params).await?;

    // Convert to streaming response
    let (tx, rx) = tokio::sync::mpsc::channel(100);
    const CHUNK_SIZE: usize = 1000;

    tokio::spawn(async move {
        for chunk in bars.chunks(CHUNK_SIZE) {
            let chunk_data = BarChunk {
                bars: chunk.to_vec(),
                is_last: chunk.len() < CHUNK_SIZE,
            };

            if tx.send(Ok(chunk_data)).await.is_err() {
                break; // Client disconnected
            }

            tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;
        }
    });

    let stream = tokio_stream::wrappers::ReceiverStream::new(rx).map(|result| {
        match result {
            Ok(chunk) => axum::response::sse::Event::default()
                .event("bars")
                .json_data(chunk)
                .unwrap_or_else(|e| axum::response::sse::Event::default().event("error").data(e.to_string())),
            Err(e) => axum::response::sse::Event::default().event("error").data(e.to_string()),
        }
    });

    Ok(axum::response::Sse::new(stream)
        .keep_alive(axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("keep-alive")))
}

/// Get tick data
#[utoipa::path(
    get,
    path = "/api/v1/data/ticks",
    tag = "data",
    params(
        ("symbols" = Vec<String>, Query, description = "Comma-separated symbols"),
        ("start" = chrono::DateTime<chrono::Utc>, Query, description = "Start time (RFC3339)"),
        ("end" = chrono::DateTime<chrono::Utc>, Query, description = "End time (RFC3339)"),
        PaginationParams,
    ),
    responses(
        (status = 200, description = "Tick data", body = Vec<crate::api::rest::state::TickData>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_ticks(
    State(state): State<AppState>,
    Query(params): Query<TicksQueryParams>,
    Query(pagination): Query<PaginationParams>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    if params.start >= params.end {
        return Err(ApiError::BadRequest("Start time must be before end time".to_string()));
    }

    let symbols: Vec<String> = params.symbols.split(',').map(|s| s.trim().to_string()).collect();
    if symbols.is_empty() {
        return Err(ApiError::BadRequest("At least one symbol required".to_string()));
    }

    let ticks = state.data_service.get_ticks(symbols, params.start, params.end).await?;

    // Apply pagination
    let start = ((pagination.page - 1) * pagination.per_page) as usize;
    let end = (start + pagination.per_page as usize).min(ticks.len());
    let paginated = ticks[start..end].to_vec();

    Ok(Json(json!({
        "items": paginated,
        "page": pagination.page,
        "per_page": pagination.per_page,
        "total": ticks.len(),
    })))
}

/// Search symbols
#[utoipa::path(
    get,
    path = "/api/v1/data/symbols/search",
    tag = "data",
    params(
        SymbolSearchRequest,
    ),
    responses(
        (status = 200, description = "Matching symbols", body = Vec<crate::api::rest::state::SymbolInfo>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn search_symbols(
    State(state): State<AppState>,
    Query(params): Query<SymbolSearchRequest>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let symbols = state.data_service.search_symbols(params).await?;

    Ok(Json(json!({
        "items": symbols,
        "total": symbols.len(),
    })))
}

/// Get symbol details
#[utoipa::path(
    get,
    path = "/api/v1/data/symbols/{symbol}",
    tag = "data",
    params(
        ("symbol" = String, Path, description = "Symbol to look up"),
    ),
    responses(
        (status = 200, description = "Symbol details", body = crate::api::rest::state::SymbolInfo),
        (status = 404, description = "Symbol not found"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn get_symbol(
    State(state): State<AppState>,
    axum::extract::Path(symbol): axum::extract::Path<String>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let request = SymbolSearchRequest {
        query: symbol.clone(),
        exchange: None,
        asset_type: None,
        limit: 1,
    };

    let symbols = state.data_service.search_symbols(request).await?;
    let symbol_info = symbols.into_iter().next()
        .ok_or_else(|| ApiError::NotFound(format!("Symbol '{}' not found", symbol)))?;

    Ok(Json(symbol_info))
}

/// Get data provider status
#[utoipa::path(
    get,
    path = "/api/v1/data/providers/status",
    tag = "data",
    responses(
        (status = 200, description = "Provider status", body = crate::api::rest::state::ProviderStatus),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn provider_status(
    State(state): State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    let status = state.data_service.get_provider_status().await?;
    Ok(Json(status))
}

/// Get available exchanges
#[utoipa::path(
    get,
    path = "/api/v1/data/exchanges",
    tag = "data",
    responses(
        (status = 200, description = "List of exchanges", body = Vec<ExchangeInfo>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_exchanges(
    _state: State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Placeholder
    Ok(Json(json!([
        {"code": "NASDAQ", "name": "NASDAQ Stock Market", "timezone": "America/New_York", "currency": "USD"},
        {"code": "NYSE", "name": "New York Stock Exchange", "timezone": "America/New_York", "currency": "USD"},
        {"code": "LSE", "name": "London Stock Exchange", "timezone": "Europe/London", "currency": "GBP"},
        {"code": "TSE", "name": "Tokyo Stock Exchange", "timezone": "Asia/Tokyo", "currency": "JPY"},
    ])))
}

/// Get available asset types
#[utoipa::path(
    get,
    path = "/api/v1/data/asset-types",
    tag = "data",
    responses(
        (status = 200, description = "List of asset types", body = Vec<AssetTypeInfo>),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal server error"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub async fn list_asset_types(
    _state: State<AppState>,
    _user: AuthenticatedUser,
) -> ApiResult<impl IntoResponse> {
    // Placeholder
    Ok(Json(json!([
        {"code": "equity", "name": "Equity", "description": "Stocks and ETFs"},
        {"code": "option", "name": "Option", "description": "Options contracts"},
        {"code": "future", "name": "Future", "description": "Futures contracts"},
        {"code": "forex", "name": "Forex", "description": "Foreign exchange pairs"},
        {"code": "crypto", "name": "Cryptocurrency", "description": "Digital assets"},
        {"code": "bond", "name": "Bond", "description": "Fixed income securities"},
    ])))
}

// Query parameter structs

#[derive(Debug, serde::Deserialize)]
pub struct TicksQueryParams {
    pub symbols: String,
    pub start: chrono::DateTime<chrono::Utc>,
    pub end: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct BarChunk {
    pub bars: Vec<crate::api::rest::state::BarData>,
    pub is_last: bool,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ExchangeInfo {
    pub code: String,
    pub name: String,
    pub timezone: String,
    pub currency: String,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct AssetTypeInfo {
    pub code: String,
    pub name: String,
    pub description: String,
}