//! API Layer
//!
//! Contains REST, gRPC, and GraphQL implementations

pub mod auth;
pub mod rate_limit;
pub mod rest;
pub mod grpc;
pub mod graphql;

/// Re-export commonly used types
pub use rest::{create_router, AppState, ApiConfig};
pub use auth::{AuthService, JwtAuth, ApiKeyAuth, JwtClaims, ApiKeyInfo};
pub use rate_limit::{RateLimiter, TokenBucketLimiter, RedisRateLimiter, CostModel, CostCalculator};