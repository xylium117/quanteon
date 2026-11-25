use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    extract::Request,
    http::{HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Router,
};
use axum_extra::TypedHeader;
use tower::ServiceBuilder;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    limit::RequestBodyLimitLayer,
    propagate_header::PropagateHeaderLayer,
    request_id::{MakeRequestId, RequestId, SetRequestIdLayer},
    sensitive_headers::SetSensitiveHeadersLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::{
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
    Modify, OpenApi,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_redoc::{Redoc, Servable};
use utoipa_swagger_ui::SwaggerUi;

use crate::api::auth::{ApiKeyAuth, JwtAuth};
use crate::api::rate_limit::RateLimitLayer;
use crate::api::rest::handlers::{
    calibration, compute, data, distributions, portfolio, viz,
};
use crate::api::rest::middleware::{problem_details_error_handler, ProblemDetailsResponse};
use crate::api::rest::validation::{Json, Path, Query};

/// Request ID generator using UUID v7
#[derive(Clone, Copy)]
struct UuidRequestId;

impl MakeRequestId for UuidRequestId {
    fn make_request_id<B>(&mut self, _request: &axum::http::Request<B>) -> Option<RequestId> {
        let uuid = uuid::Uuid::now_v7();
        Some(RequestId::new(HeaderValue::from_str(&uuid.to_string()).ok()?))
    }
}

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<ApiConfig>,
    pub jwt_auth: JwtAuth,
    pub api_key_auth: ApiKeyAuth,
    pub rate_limiter: Arc<dyn RateLimiter + Send + Sync>,
}

/// API configuration
#[derive(Debug, Clone)]
pub struct ApiConfig {
    pub host: String,
    pub port: u16,
    pub cors_origins: Vec<String>,
    pub max_body_size: usize,
    pub request_timeout_secs: u64,
    pub enable_compression: bool,
    pub enable_swagger: bool,
    pub enable_redoc: bool,
    pub api_version: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
            cors_origins: vec!["*".to_string()],
            max_body_size: 10 * 1024 * 1024, // 10 MB
            request_timeout_secs: 30,
            enable_compression: true,
            enable_swagger: true,
            enable_redoc: true,
            api_version: "v1".to_string(),
        }
    }
}

/// Rate limiter trait for dynamic dispatch
pub trait RateLimiter: Send + Sync {
    fn check_limit(&self, key: &str, cost: u32) -> Result<(), RateLimitExceeded>;
    fn get_limit_info(&self, key: &str) -> Option<RateLimitInfo>;
}

#[derive(Debug, Clone)]
pub struct RateLimitInfo {
    pub limit: u32,
    pub remaining: u32,
    pub reset_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, thiserror::Error)]
#[error("Rate limit exceeded: retry after {retry_after_secs}s")]
pub struct RateLimitExceeded {
    pub retry_after_secs: u64,
    pub limit: u32,
    pub remaining: u32,
}

impl IntoResponse for RateLimitExceeded {
    fn into_response(self) -> Response {
        ProblemDetailsResponse {
            status: StatusCode::TOO_MANY_REQUESTS,
            title: "Rate Limit Exceeded".to_string(),
            detail: self.to_string(),
            instance: None,
            error_type: "rate_limit_exceeded".to_string(),
        }
        .into_response()
    }
}

/// Main API router creation
pub fn create_router(state: AppState) -> Router {
    let api_version = state.config.api_version.clone();
    let api_prefix = format!("/api/{}", api_version);

    // Build middleware stack
    let middleware_stack = ServiceBuilder::new()
        .layer(SetRequestIdLayer::new(UuidRequestId))
        .layer(PropagateHeaderLayer::new(axum::http::header::HeaderName::from_static(
            "x-request-id",
        )))
        .layer(SetSensitiveHeadersLayer::new(std::iter::once(
            axum::http::header::AUTHORIZATION,
        )))
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(state.config.cors_origins.clone().into_iter().map(|o| o.parse().unwrap()).collect::<Vec<_>>())
                .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
                .allow_headers(Any)
                .allow_credentials(true)
                .expose_headers([axum::http::header::HeaderName::from_static("x-request-id")]),
        )
        .layer(RequestBodyLimitLayer::new(state.config.max_body_size))
        .layer(TimeoutLayer::new(Duration::from_secs(state.config.request_timeout_secs)));

    // Compression layer
    let compression_layer = if state.config.enable_compression {
        Some(CompressionLayer::new().gzip(true).brotli(true).zstd(true))
    } else {
        None
    };

    // Create the OpenAPI router with all endpoints
    let (router, api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest(
            &format!("{}/distributions", api_prefix),
            distributions::router(state.clone()),
        )
        .nest(
            &format!("{}/compute", api_prefix),
            compute::router(state.clone()),
        )
        .nest(&format!("{}/data", api_prefix), data::router(state.clone()))
        .nest(
            &format!("{}/portfolio", api_prefix),
            portfolio::router(state.clone()),
        )
        .nest(
            &format!("{}/calibration", api_prefix),
            calibration::router(state.clone()),
        )
        .nest(&format!("{}/viz", api_prefix), viz::router(state.clone()))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ))
        .layer(middleware::from_fn(idempotency_middleware))
        .layer(middleware::from_fn(problem_details_error_handler))
        .split_for_parts();

    // Add middleware layers
    let mut router = router
        .layer(middleware_stack)
        .layer(middleware::from_fn(add_security_headers));

    if let Some(compression) = compression_layer {
        router = router.layer(compression);
    }

    // Add health check endpoints
    router = router
        .route("/health", get(health_check))
        .route("/ready", get(readiness_check))
        .route("/api/info", get(api_info));

    // Add OpenAPI documentation endpoints
    if state.config.enable_swagger {
        router = router.merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", api.clone()));
    }
    if state.config.enable_redoc {
        router = router.merge(Redoc::with_url("/redoc", api.clone()));
    }

    router
}

/// Authentication middleware
async fn auth_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    // Try JWT first
    if let Ok(auth) = TypedHeader::<axum_extra::headers::Authorization<axum_extra::headers::authorization::Bearer>>::try_from_request(&request, &()).await {
        let token = auth.token();
        if let Ok(claims) = state.jwt_auth.validate_token(token).await {
            request.extensions_mut().insert(claims);
            return next.run(request).await;
        }
    }

    // Try API Key
    if let Ok(api_key) = TypedHeader::<ApiKeyAuth>::try_from_request(&request, &()).await {
        if let Ok(key_info) = state.api_key_auth.validate_key(&api_key.0).await {
            request.extensions_mut().insert(key_info);
            return next.run(request).await;
        }
    }

    // No auth - allow public endpoints, reject private ones
    // In practice, you'd check if the path requires auth
    next.run(request).await
}

/// Rate limiting middleware
async fn rate_limit_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    // Extract client identifier (IP, API key, or JWT subject)
    let client_id = extract_client_id(&request, &state);
    let endpoint_cost = get_endpoint_cost(request.uri().path());

    if let Err(e) = state.rate_limiter.check_limit(&client_id, endpoint_cost) {
        let mut response = e.into_response();
        if let Some(info) = state.rate_limiter.get_limit_info(&client_id) {
            response.headers_mut().insert(
                "X-RateLimit-Limit",
                info.limit.to_string().parse().unwrap(),
            );
            response.headers_mut().insert(
                "X-RateLimit-Remaining",
                info.remaining.to_string().parse().unwrap(),
            );
            response.headers_mut().insert(
                "X-RateLimit-Reset",
                info.reset_at.timestamp().to_string().parse().unwrap(),
            );
        }
        return response;
    }

    let mut response = next.run(request).await;

    // Add rate limit headers to response
    if let Some(info) = state.rate_limiter.get_limit_info(&client_id) {
        response.headers_mut().insert(
            "X-RateLimit-Limit",
            info.limit.to_string().parse().unwrap(),
        );
        response.headers_mut().insert(
            "X-RateLimit-Remaining",
            info.remaining.to_string().parse().unwrap(),
        );
        response.headers_mut().insert(
            "X-RateLimit-Reset",
            info.reset_at.timestamp().to_string().parse().unwrap(),
        );
    }

    response
}

/// Idempotency middleware for mutating operations
async fn idempotency_middleware(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();

    // Only apply to mutating methods
    if !matches!(method, Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        return next.run(request).await;
    }

    // Check for idempotency key
    let idempotency_key = request
        .headers()
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    // Store in extensions for handlers to use
    let mut request = request;
    request.extensions_mut().insert(IdempotencyKey(idempotency_key));

    next.run(request).await
}

/// Security headers middleware
async fn add_security_headers(mut response: Response, next: Next) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        "X-Frame-Options",
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        "X-XSS-Protection",
        HeaderValue::from_static("1; mode=block"),
    );
    headers.insert(
        "Referrer-Policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        "Permissions-Policy",
        HeaderValue::from_static("geolocation=(), microphone=(), camera=()"),
    );
    response
}

/// Health check endpoint
async fn health_check() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status": "healthy"})))
}

/// Readiness check endpoint
async fn readiness_check() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status": "ready"})))
}

/// API info endpoint
async fn api_info(axum::extract::State(state): axum::extract::State<AppState>) -> impl IntoResponse {
    Json(ApiInfo {
        name: "Quanteon API".to_string(),
        version: state.config.api_version.clone(),
        description: "Quantitative Finance API for distributions, compute, data, portfolio, calibration, and visualization".to_string(),
        docs_url: "/swagger-ui".to_string(),
        redoc_url: "/redoc".to_string(),
    })
}

fn extract_client_id(request: &Request, state: &AppState) -> String {
    // Try to get from JWT claims
    if let Some(claims) = request.extensions().get::<JwtClaims>() {
        return format!("jwt:{}", claims.sub);
    }

    // Try to get from API key
    if let Some(key_info) = request.extensions().get::<ApiKeyInfo>() {
        return format!("apikey:{}", key_info.key_id);
    }

    // Fall back to IP address
    request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|s| format!("ip:{}", s.split(',').next().unwrap().trim()))
        .unwrap_or_else(|| "ip:unknown".to_string())
}

fn get_endpoint_cost(path: &str) -> u32 {
    // Cost model: compute-heavy operations cost more
    if path.contains("/compute/monte-carlo") || path.contains("/calibration/estimate") {
        100
    } else if path.contains("/portfolio/optimize") || path.contains("/portfolio/backtest") {
        50
    } else if path.contains("/compute/") || path.contains("/calibration/") {
        10
    } else if path.contains("/data/") {
        5
    } else {
        1
    }
}

// Re-export for handlers
pub use crate::api::auth::{JwtClaims, ApiKeyInfo};

/// Idempotency key extracted from request
#[derive(Clone, Debug)]
pub struct IdempotencyKey(pub Option<String>);

/// OpenAPI documentation
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Quanteon API",
        version = "1.0.0",
        description = "Quantitative Finance API for distributions, compute, data, portfolio, calibration, and visualization",
        contact(name = "Quanteon Team", email = "api@quanteon.example.com"),
        license(name = "MIT OR Apache-2.0", url = "https://opensource.org/licenses/MIT")
    ),
    servers(
        (url = "http://localhost:8080", description = "Development server"),
        (url = "https://api.quanteon.example.com", description = "Production server")
    ),
    tags(
        (name = "distributions", description = "Probability distributions CRUD and operations"),
        (name = "compute", description = "Monte Carlo simulation and analytical pricing"),
        (name = "data", description = "Market data access and provider management"),
        (name = "portfolio", description = "Portfolio optimization, risk metrics, and backtesting"),
        (name = "calibration", description = "Model calibration and parameter estimation"),
        (name = "visualization", description = "Chart rendering and export"),
        (name = "system", description = "Health, readiness, and API information")
    ),
    modifiers(&SecurityAddon)
)]
struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(utoipa::openapi::security::Http::new(
                    utoipa::openapi::security::HttpAuthScheme::Bearer,
                )),
            );
            components.add_security_scheme(
                "api_key",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-API-Key"))),
            );
        }
    }
}

/// API info response
#[derive(serde::Serialize, utoipa::ToSchema)]
struct ApiInfo {
    name: String,
    version: String,
    description: String,
    docs_url: String,
    redoc_url: String,
}