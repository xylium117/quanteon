//! REST API router, OpenAPI 3.1 documentation, and middleware stack.

pub mod error;
pub mod handlers;
pub mod middleware;
pub mod state;
pub mod validation;

pub use state::AppState;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self as axum_mw, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use std::time::Duration;
use tower::ServiceBuilder;
use tower_http::{
    cors::{Any, CorsLayer},
    propagate_header::PropagateHeaderLayer,
    request_id::SetRequestIdLayer,
    sensitive_headers::SetSensitiveHeadersLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::{
    openapi::security::{ApiKey, ApiKeyValue, Http, HttpAuthScheme, SecurityScheme},
    Modify, OpenApi,
};

use crate::api::graphql;
use crate::api::rest::handlers::{
    calibration, compute, data, distributions, jobs, portfolio, stats, viz,
};
use crate::api::rest::middleware::{add_security_headers, UuidRequestIdMaker};
use crate::api::ws;

pub fn create_router(state: AppState) -> Router {
    let api_prefix = format!("/api/{}", state.config.api_version);

    let cors = if state.config.cors_origins.iter().any(|o| o == "*") {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers(Any)
    } else {
        let origins: Vec<HeaderValue> = state
            .config
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers(Any)
    };

    let middleware_stack = ServiceBuilder::new()
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::x_request_id(UuidRequestIdMaker))
        .layer(PropagateHeaderLayer::new(
            axum::http::header::HeaderName::from_static("x-request-id"),
        ))
        .layer(SetSensitiveHeadersLayer::new(std::iter::once(
            header::AUTHORIZATION,
        )))
        .layer(cors)
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(state.config.request_timeout_secs),
        ));

    let api_routes = Router::new()
        .nest(
            &format!("{}/distributions", api_prefix),
            distributions::router(),
        )
        .nest(&format!("{}/compute", api_prefix), compute::router())
        .nest(&format!("{}/stats", api_prefix), stats::router())
        .nest(&format!("{}/data", api_prefix), data::router())
        .nest(&format!("{}/portfolio", api_prefix), portfolio::router())
        .nest(
            &format!("{}/calibration", api_prefix),
            calibration::router(),
        )
        .nest(&format!("{}/viz", api_prefix), viz::router())
        .nest(&format!("{}/jobs", api_prefix), jobs::router())
        .layer(axum_mw::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ));

    let mut app = Router::new()
        .merge(api_routes)
        .merge(graphql::router())
        .merge(ws::router())
        .route("/health", get(health_check))
        .route("/ready", get(readiness_check))
        .route("/metrics", get(prometheus_metrics))
        .route("/api/info", get(api_info))
        .with_state(state.clone());

    let openapi = ApiDoc::openapi();
    let openapi_json = openapi.clone();
    app = app.route(
        "/api-docs/openapi.json",
        get(move || async move { Json(openapi_json) }),
    );
    if state.config.enable_swagger {
        app = app.route(
            "/swagger-ui",
            get(|| async {
                axum::response::Html(
                    r#"<!DOCTYPE html><html><head><title>Quanteon Swagger UI</title></head><body><h1>Quanteon OpenAPI 3.1</h1><p>Spec: <a href="/api-docs/openapi.json">/api-docs/openapi.json</a></p></body></html>"#,
                )
            }),
        );
    }
    if state.config.enable_redoc {
        app = app.route(
            "/redoc",
            get(|| async {
                axum::response::Html(
                    r#"<!DOCTYPE html><html><head><title>Quanteon ReDoc</title></head><body><h1>Quanteon API Documentation</h1><p>OpenAPI 3.1 Spec: <a href="/api-docs/openapi.json">/api-docs/openapi.json</a></p></body></html>"#,
                )
            }),
        );
    }

    app.layer(middleware_stack)
        .layer(axum_mw::from_fn(add_security_headers))
}

async fn rate_limit_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let client_id = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|ip| format!("ip:{}", ip.trim()))
        .unwrap_or_else(|| "ip:local".to_string());

    let path = request.uri().path();
    let cost = if path.contains("/compute/monte-carlo") || path.contains("/calibration/estimate") {
        50
    } else if path.contains("/portfolio/optimize") || path.contains("/portfolio/backtest") {
        25
    } else {
        1
    };

    if let Err(e) = state.rate_limiter.check_limit(&client_id, cost).await {
        return e.into_response();
    }

    let mut response = next.run(request).await;
    if let Some(info) = state.rate_limiter.get_limit_info(&client_id).await {
        if let Ok(v) = info.limit.to_string().parse() {
            response.headers_mut().insert("X-RateLimit-Limit", v);
        }
        if let Ok(v) = info.remaining.to_string().parse() {
            response.headers_mut().insert("X-RateLimit-Remaining", v);
        }
        if let Ok(v) = info.reset_at.timestamp().to_string().parse() {
            response.headers_mut().insert("X-RateLimit-Reset", v);
        }
    }
    response
}

async fn health_check() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({"status": "healthy"})),
    )
}

async fn readiness_check(State(state): State<AppState>) -> impl IntoResponse {
    let uptime_secs = (chrono::Utc::now() - state.start_time).num_seconds();
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "ready",
            "uptime_secs": uptime_secs,
        })),
    )
}

async fn prometheus_metrics(State(state): State<AppState>) -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        state.observability.render_metrics(),
    )
}

async fn api_info(State(state): State<AppState>) -> impl IntoResponse {
    Json(serde_json::json!({
        "name": "Quanteon API",
        "version": state.config.api_version,
        "docs_url": "/swagger-ui",
        "redoc_url": "/redoc",
        "graphql_url": "/graphql",
        "metrics_url": "/metrics",
    }))
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Quanteon API",
        version = "1.0.0",
        description = "Quantitative Finance API for distributions, compute, stats, data, portfolio, calibration, and visualization"
    ),
    paths(
        distributions::list_distributions,
        distributions::get_distribution,
        distributions::fit_distribution,
        distributions::sample_distribution,
        compute::monte_carlo,
        compute::analytical_price,
        compute::greeks,
        data::get_bars,
        data::search_symbols,
        data::provider_status,
        portfolio::optimize_portfolio,
        portfolio::submit_backtest,
        calibration::submit_calibration,
        calibration::list_calibration_models,
        viz::render_chart,
        viz::list_templates,
    ),
    components(schemas(
        crate::services::distributions::DistributionInfo,
        crate::services::distributions::FitResult,
        crate::services::distributions::GoodnessOfFit,
        crate::services::compute::MonteCarloResult,
        crate::services::compute::MonteCarloStatistics,
        crate::services::compute::Percentile,
        crate::services::compute::PricingResult,
        crate::services::compute::GreeksResult,
        crate::services::data::BarData,
        crate::services::data::SymbolInfo,
        crate::services::data::ProviderStatus,
        crate::services::data::ProviderInfo,
        crate::services::portfolio::OptimizationResult,
        crate::services::portfolio::BacktestJobResponse,
        crate::services::portfolio::BacktestStatus,
        crate::services::calibration::CalibrationJobResponse,
        crate::services::calibration::CalibrationStatus,
        crate::services::viz::VizRenderResult,
        crate::services::viz::ChartTemplate,
    )),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
            );
            components.add_security_scheme(
                "api_key",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-API-Key"))),
            );
        }
    }
}
