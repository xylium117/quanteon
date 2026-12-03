//! Canonical Application State for all API transports.

use crate::api::auth::AuthService;
use crate::api::rate_limit::RateLimiter;
use crate::infra::{Observability, ServerConfig};
use crate::services::AppServices;
use axum::extract::FromRef;
use chrono::{DateTime, Utc};
use std::sync::Arc;

/// Unified application state shared across REST, WebSockets, GraphQL, and gRPC.
#[derive(Clone, FromRef)]
pub struct AppState {
    pub config: Arc<ServerConfig>,
    pub services: AppServices,
    pub auth: Arc<AuthService>,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub observability: Observability,
    pub start_time: DateTime<Utc>,
}
