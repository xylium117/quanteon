//! Infrastructure layer for Quanteon Server.
//!
//! Provides centralized configuration, caching, bounded background job execution,
//! and observability (tracing, Prometheus metrics, health/readiness).

pub mod cache;
pub mod config;
pub mod jobs;
pub mod observability;

pub use cache::{CacheBackend, CacheService};
pub use config::{EnvironmentProfile, ServerConfig};
pub use jobs::{JobContext, JobEvent, JobId, JobInfo, JobManager, JobStatus};
pub use observability::Observability;

/// Re-export for documentation: `std::task::Context` used by tower::Service trait.
pub use std::task::Context;

/// Re-export for documentation: `tower::dispatch::Dispatcher` used by tower middleware.
#[allow(unused_imports)]
pub use tower::dispatch::Dispatcher as _dispatcher;
