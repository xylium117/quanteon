//! API Layer
//!
//! Contains REST, gRPC, GraphQL, WebSocket, Authentication, and Rate Limiting.

pub mod auth;
pub mod graphql;
pub mod grpc;
pub mod rate_limit;
pub mod rest;
pub mod ws;

pub use auth::{ApiKeyInfo, AuthConfig, AuthService, JwtClaims};
pub use rate_limit::{
    CostModel, RateLimitExceeded, RateLimitInfo, RateLimiter, RedisRateLimiter, TokenBucketLimiter,
};
pub use rest::{create_router, AppState};
