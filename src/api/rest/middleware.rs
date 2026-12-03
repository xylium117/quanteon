//! Middleware and extractors for the REST API.

use crate::api::auth::JwtClaims;
use crate::api::rest::error::ApiError;
use crate::api::rest::state::AppState;
use axum::{
    extract::{FromRequestParts, Request},
    http::{header, request::Parts, HeaderValue},
    middleware::Next,
    response::Response,
};
use axum_extra::extract::cookie::CookieJar;
use tower_http::request_id::{MakeRequestId, RequestId};
use uuid::Uuid;

/// Custom request ID maker using UUID v7 (time-ordered).
#[derive(Clone, Default)]
pub struct UuidRequestIdMaker;

impl MakeRequestId for UuidRequestIdMaker {
    fn make_request_id<B>(&mut self, _request: &axum::http::Request<B>) -> Option<RequestId> {
        Some(RequestId::new(Uuid::now_v7().to_string().parse().ok()?))
    }
}

/// Authenticated user extractor supporting Bearer JWT, `X-API-Key`, and cookie `access_token`.
#[derive(Debug, Clone)]
pub struct AuthenticatedUser(pub JwtClaims);

#[axum::async_trait]
impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        // 1. Try Bearer JWT
        if let Some(token) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
        {
            let claims = state
                .auth
                .validate_token(token)
                .await
                .map_err(|e| ApiError::Unauthorized(e.to_string()))?;
            return Ok(AuthenticatedUser(claims));
        }

        // 2. Try X-API-Key
        if let Some(raw_key) = parts
            .headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
        {
            let info = state
                .auth
                .validate_api_key(raw_key)
                .map_err(|e| ApiError::Unauthorized(e.to_string()))?;
            return Ok(AuthenticatedUser(JwtClaims {
                sub: format!("apikey:{}", info.key_id),
                email: None,
                roles: info.roles,
                scopes: info.scopes,
                tenant_id: None,
                exp: usize::MAX,
                iat: 0,
                iss: state.config.jwt_issuer.clone(),
                aud: state.config.jwt_audience.clone(),
            }));
        }

        // 3. Try cookie
        let jar = CookieJar::from_headers(&parts.headers);
        if let Some(cookie) = jar.get("access_token") {
            let claims = state
                .auth
                .validate_token(cookie.value())
                .await
                .map_err(|e| ApiError::Unauthorized(e.to_string()))?;
            return Ok(AuthenticatedUser(claims));
        }

        // 4. Development-only anonymous fallback if explicitly enabled
        if state.auth.allow_anonymous_dev() {
            return Ok(AuthenticatedUser(JwtClaims {
                sub: "dev-anonymous".to_string(),
                email: None,
                roles: vec!["developer".to_string()],
                scopes: vec!["read".to_string(), "write".to_string()],
                tenant_id: None,
                exp: usize::MAX,
                iat: 0,
                iss: state.config.jwt_issuer.clone(),
                aud: state.config.jwt_audience.clone(),
            }));
        }

        Err(ApiError::Unauthorized(
            "Missing Bearer token or X-API-Key".to_string(),
        ))
    }
}

/// Optional authenticated user extractor.
#[derive(Debug, Clone)]
pub struct OptionalUser(pub Option<JwtClaims>);

#[axum::async_trait]
impl FromRequestParts<AppState> for OptionalUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match AuthenticatedUser::from_request_parts(parts, state).await {
            Ok(AuthenticatedUser(c)) => Ok(OptionalUser(Some(c))),
            Err(_) => Ok(OptionalUser(None)),
        }
    }
}

/// Check that the authenticated user possesses the required scope (or admin role).
pub fn require_scope(user: &AuthenticatedUser, scope: &str) -> Result<(), ApiError> {
    if user.0.scopes.iter().any(|s| s == scope) || user.0.roles.iter().any(|r| r == "admin") {
        Ok(())
    } else {
        Err(ApiError::Forbidden(format!("Required scope: {}", scope)))
    }
}

/// Check that the authenticated user possesses the required role.
pub fn require_role(user: &AuthenticatedUser, role: &str) -> Result<(), ApiError> {
    if user.0.roles.iter().any(|r| r == role || r == "admin") {
        Ok(())
    } else {
        Err(ApiError::Forbidden(format!("Required role: {}", role)))
    }
}

/// Security headers middleware.
pub async fn add_security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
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
