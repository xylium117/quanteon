//! Middleware stack for the REST API
//!
//! Includes authentication, rate limiting, CORS, compression, request ID, timeout, and tracing.

use axum::{
    body::Body,
    extract::{MatchedPath, Request},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::Router,
};
use axum_extra::extract::cookie::CookieJar;
use governor::{Quota, RateLimiter};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tower::ServiceBuilder;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    decompression::{DecompressionLayer, RequestDecompression},
    limit::RequestBodyLimitLayer,
    propagate_header::PropagateHeaderLayer,
    request_id::{MakeRequestId, RequestId, SetRequestIdLayer},
    sensitive_headers::SetSensitiveHeadersLayer,
    timeout::TimeoutLayer,
    trace::{DefaultMakeSpan, DefaultOnRequest, DefaultOnResponse, TraceLayer},
    LatencyUnit,
};
use tracing::{info_span, Span, field, Level};
use uuid::Uuid;

use crate::api::rest::error::ApiError;
use crate::api::rest::state::AppState;

/// Custom request ID maker using UUID v7 (time-ordered)
#[derive(Clone, Default)]
pub struct UuidRequestIdMaker;

impl MakeRequestId for UuidRequestIdMaker {
    fn make_request_id<B>(&mut self, _request: &axum::http::Request<B>) -> Option<RequestId> {
        Some(RequestId::new(Uuid::now_v7().to_string().parse().unwrap()))
    }
}

/// Request ID extractor for handlers
pub fn get_request_id(req: &Request) -> String {
    req.headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string()
}

/// Authentication claims
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Claims {
    pub sub: String,           // User ID
    pub email: Option<String>,
    pub roles: Vec<String>,
    pub scopes: Vec<String>,
    pub tenant_id: Option<String>,
    pub exp: usize,
    pub iat: usize,
}

/// Authenticated user extractor
pub struct AuthenticatedUser(pub Claims);

impl axum::extract::FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // Try Authorization header first
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));

        // Fall back to cookie
        let token = if let Some(token) = auth_header {
            token.to_string()
        } else {
            let jar = CookieJar::from_headers(&parts.headers);
            jar.get("access_token")
                .map(|c| c.value().to_string())
                .ok_or(ApiError::Unauthorized("Missing authentication token".to_string()))?
        };

        let claims = state.auth.verify_token(&token).await?;
        Ok(AuthenticatedUser(claims))
    }
}

/// Optional authenticated user
pub struct OptionalUser(pub Option<Claims>);

impl axum::extract::FromRequestParts<AppState> for OptionalUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));

        let token = if let Some(token) = auth_header {
            Some(token.to_string())
        } else {
            let jar = CookieJar::from_headers(&parts.headers);
            jar.get("access_token").map(|c| c.value().to_string())
        };

        let claims = if let Some(token) = token {
            Some(state.auth.verify_token(&token).await?)
        } else {
            None
        };

        Ok(OptionalUser(claims))
    }
}

/// Scope-based authorization
pub fn require_scope(scope: &str) -> impl Fn(AuthenticatedUser) -> Result<(), ApiError> + Clone {
    let scope = scope.to_string();
    move |user: AuthenticatedUser| {
        if user.0.scopes.contains(&scope) || user.0.roles.contains(&"admin".to_string()) {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!("Required scope: {}", scope)))
        }
    }
}

/// Role-based authorization
pub fn require_role(role: &str) -> impl Fn(AuthenticatedUser) -> Result<(), ApiError> + Clone {
    let role = role.to_string();
    move |user: AuthenticatedUser| {
        if user.0.roles.contains(&role) || user.0.roles.contains(&"admin".to_string()) {
            Ok(())
        } else {
            Err(ApiError::Forbidden(format!("Required role: {}", role)))
        }
    }
}

/// Tenant isolation middleware
pub async fn tenant_isolation(
    user: AuthenticatedUser,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let tenant_id = user.0.tenant_id.clone().unwrap_or_else(|| "default".to_string());

    // Add tenant ID to request extensions for handlers to use
    let mut request = request;
    request.extensions_mut().insert(tenant_id);

    Ok(next.run(request).await)
}

/// Rate limiting configuration
#[derive(Clone)]
pub struct RateLimitConfig {
    pub requests_per_minute: u32,
    pub burst: u32,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            requests_per_minute: 60,
            burst: 10,
        }
    }
}

/// Create rate limiter layer
pub fn rate_limit_layer(config: RateLimitConfig) -> tower::LayerFn<fn(Request) -> Result<Request, ApiError>> {
    let limiter = Arc::new(
        RateLimiter::direct(Quota::per_minute(config.requests_per_minute).allow_burst(config.burst))
    );

    tower::LayerFn::new(move |req: Request| {
        let limiter = limiter.clone();
        let path = req.uri().path().to_string();
        let method = req.method().clone();

        async move {
            // Use IP + path as key (in production, use authenticated user ID)
            let key = get_client_ip(&req).unwrap_or_else(|| "unknown".to_string());
            let key = format!("{}:{}:{}", key, method, path);

            // For simplicity, we use a global limiter. In production, use a keyed limiter.
            if limiter.check().is_err() {
                return Err(ApiError::RateLimited);
            }

            Ok(req)
        }
    })
}

/// Get client IP from request
fn get_client_ip(req: &Request) -> Option<String> {
    // Check X-Forwarded-For header
    if let Some(forwarded) = req.headers().get("x-forwarded-for") {
        if let Ok(s) = forwarded.to_str() {
            return s.split(',').next().map(|s| s.trim().to_string());
        }
    }

    // Check X-Real-IP header
    if let Some(real_ip) = req.headers().get("x-real-ip") {
        if let Ok(s) = real_ip.to_str() {
            return Some(s.to_string());
        }
    }

    // Fall back to connection info (not available in extractor easily)
    None
}

/// Request/response logging middleware
pub fn trace_layer() -> TraceLayer<axum::body::Body, DefaultMakeSpan, DefaultOnRequest, DefaultOnResponse> {
    TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().include_headers(true))
        .on_request(DefaultOnRequest::new().level(Level::INFO))
        .on_response(
            DefaultOnResponse::new()
                .level(Level::INFO)
                .latency_unit(LatencyUnit::Millis),
        )
        .on_failure(
            tower_http::trace::DefaultOnFailure::new()
                .level(Level::ERROR)
                .latency_unit(LatencyUnit::Millis),
        )
}

/// Compression layer (gzip, brotli, zstd)
pub fn compression_layer() -> CompressionLayer {
    CompressionLayer::new()
        .gzip(true)
        .brotli(true)
        .zstd(true)
        .quality(tower_http::compression::Quality::Default)
}

/// Decompression layer for request bodies
pub fn decompression_layer() -> DecompressionLayer {
    RequestDecompression::new()
        .gzip(true)
        .brotli(true)
        .zstd(true)
}

/// CORS layer
pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE, Method::OPTIONS])
        .allow_headers(Any)
        .allow_credentials(true)
        .max_age(Duration::from_secs(3600))
}

/// Request body size limit (10MB default)
pub fn body_limit_layer() -> RequestBodyLimitLayer {
    RequestBodyLimitLayer::new(10 * 1024 * 1024)
}

/// Timeout layer (30 seconds default)
pub fn timeout_layer() -> TimeoutLayer {
    TimeoutLayer::new(Duration::from_secs(30))
}

/// Request ID layer
pub fn request_id_layer() -> SetRequestIdLayer<UuidRequestIdMaker> {
    SetRequestIdLayer::new(UuidRequestIdMaker::default())
}

/// Sensitive headers layer (prevents logging of auth tokens)
pub fn sensitive_headers_layer() -> SetSensitiveHeadersLayer {
    SetSensitiveHeadersLayer::new(std::iter::once(axum::http::header::AUTHORIZATION))
}

/// Propagate request ID to response headers
pub fn propagate_request_id_layer() -> PropagateHeaderLayer<HeaderName> {
    PropagateHeaderLayer::new(axum::http::header::HeaderName::from_static("x-request-id"))
}

/// Build the complete middleware stack
pub fn middleware_stack() -> ServiceBuilder<
    tower::layer::LayerFn<fn(axum::Router) -> axum::Router>,
> {
    ServiceBuilder::new()
        // Request ID (outermost - added first, runs last on response)
        .layer(request_id_layer())
        // Propagate request ID to response
        .layer(propagate_request_id_layer())
        // Tracing (logs request/response)
        .layer(trace_layer())
        // Timeout
        .layer(timeout_layer())
        // Request body limit
        .layer(body_limit_layer())
        // Decompression (handles compressed request bodies)
        .layer(decompression_layer())
        // Compression (compresses responses)
        .layer(compression_layer())
        // CORS
        .layer(cors_layer())
        // Sensitive headers (prevents logging auth)
        .layer(sensitive_headers_layer())
}

/// Idempotency middleware for mutating operations
pub async fn idempotency_middleware(
    state: AppState,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let method = request.method().clone();
    let path = request.uri().path().to_string();

    // Only apply to mutating methods
    if !matches!(method, Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        return Ok(next.run(request).await);
    }

    // Extract idempotency key
    let idempotency_key = request
        .headers()
        .get("Idempotency-Key")
        .or_else(|| request.headers().get("idempotency-key"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let Some(key) = idempotency_key else {
        return Ok(next.run(request).await);
    };

    if key.is_empty() {
        return Err(ApiError::BadRequest("Idempotency-Key cannot be empty".to_string()));
    }

    // Check if we have a cached response
    let cache_key = format!("idempotency:{}:{}:{}", key, method, path);

    if let Some(cached) = state.cache.get(&cache_key).await? {
        let mut response = Response::builder()
            .status(StatusCode::OK)
            .header("X-Idempotency-Replay", "true")
            .body(Body::from(cached))
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        return Ok(response);
    }

    // Store request body for idempotency check
    let (parts, body) = request.into_parts();
    let body_bytes = axum::body::to_bytes(body, usize::MAX).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    let request_body = String::from_utf8_lossy(&body_bytes).to_string();

    // Check if key exists with different body
    let body_hash_key = format!("{}:body_hash", cache_key);
    let body_hash = blake3::hash(request_body.as_bytes()).to_hex().to_string();

    if let Some(existing_hash) = state.cache.get(&body_hash_key).await? {
        if existing_hash != body_hash {
            return Err(ApiError::IdempotencyConflict);
        }
    } else {
        // Store body hash
        state.cache.set(&body_hash_key, &body_hash, Duration::from_secs(86400)).await?;
    }

    // Reconstruct request
    let request = Request::from_parts(parts, Body::from(body_bytes));

    // Process request
    let response = next.run(request).await;

    // Cache successful responses
    if response.status().is_success() {
        let (parts, body) = response.into_parts();
        let body_bytes = axum::body::to_bytes(body, usize::MAX).await.map_err(|e| ApiError::Internal(e.to_string()))?;

        state.cache.set(&cache_key, &body_bytes, Duration::from_secs(86400)).await?;

        let response = Response::from_parts(parts, Body::from(body_bytes));
        Ok(response)
    } else {
        Ok(response)
    }
}

/// Security headers middleware
pub async fn security_headers_middleware(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    let headers = response.headers_mut();
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        HeaderName::from_static("x-xss-protection"),
        HeaderValue::from_static("1; mode=block"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("geolocation=(), microphone=(), camera=()"),
    );

    response
}

/// Health check middleware (for load balancer probes)
pub async fn health_check_middleware(request: Request, next: Next) -> Response {
    if request.uri().path() == "/health" || request.uri().path() == "/healthz" {
        return Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "application/json")
            .body(Body::from(r#"{"status":"healthy"}"#))
            .unwrap();
    }

    next.run(request).await
}

/// API versioning middleware
pub async fn version_middleware(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    response.headers_mut().insert(
        HeaderName::from_static("x-api-version"),
        HeaderValue::from_static(env!("CARGO_PKG_VERSION")),
    );

    response
}