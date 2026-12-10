//! Quanteon Server binary entrypoint.

#![allow(unused_crate_dependencies)]

// lapack-src provides BLAS/LAPACK linking for ndarray-linalg (used via ndarray-linalg transitive dep)
// Import is not directly used but ensures the crate is linked for BLAS/LAPACK symbols
use lapack_src as _;

use chrono::Utc;
use quanteon_api::api::auth::{AuthConfig, AuthService};
use quanteon_api::api::rate_limit::{RateLimiter, RedisRateLimiter, TokenBucketLimiter};
use quanteon_api::api::rest::{create_router, AppState};
use quanteon_api::infra::{CacheService, JobManager, Observability, ServerConfig};
use quanteon_api::services::AppServices;
use std::sync::Arc;
use std::time::Duration;
use tokio::signal;
use tracing::{info, warn};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Arc::new(ServerConfig::from_env()?);
    let observability = Observability::init(&config.log_level);

    info!(profile = ?config.profile, "Starting Quanteon Server");

    let cache = match &config.redis_url {
        Some(url) => match CacheService::with_redis(url, Duration::from_secs(300)) {
            Ok(c) => c,
            Err(e) => {
                warn!("Redis cache unavailable ({}), falling back to in-memory", e);
                CacheService::in_memory(Duration::from_secs(300))
            }
        },
        None => CacheService::in_memory(Duration::from_secs(300)),
    };

    let jobs = JobManager::new(
        config.max_concurrent_jobs,
        Duration::from_secs(config.job_timeout_secs),
        config.job_retention_limit,
    );

    let services = AppServices::new(jobs, cache);

    let auth = Arc::new(AuthService::new(AuthConfig {
        jwt_secret: config.jwt_secret.clone(),
        jwt_issuer: config.jwt_issuer.clone(),
        jwt_audience: config.jwt_audience.clone(),
        jwks_url: config.jwt_jwks_url.clone(),
        leeway: Duration::from_secs(60),
        allow_anonymous_dev: config.allow_anonymous_dev,
    }));

    let rate_limiter: Arc<dyn RateLimiter> = match &config.redis_url {
        Some(url) => match RedisRateLimiter::new(
            url,
            config.rate_limit_default_limit,
            config.rate_limit_refill_rate,
            config.rate_limit_burst,
        ) {
            Ok(r) => Arc::new(r),
            Err(e) => {
                warn!(
                    "Redis rate limiter unavailable ({}), using in-memory token bucket",
                    e
                );
                Arc::new(TokenBucketLimiter::new(
                    config.rate_limit_default_limit,
                    config.rate_limit_refill_rate,
                    config.rate_limit_burst,
                ))
            }
        },
        None => Arc::new(TokenBucketLimiter::new(
            config.rate_limit_default_limit,
            config.rate_limit_refill_rate,
            config.rate_limit_burst,
        )),
    };

    let state = AppState {
        config: config.clone(),
        services,
        auth,
        rate_limiter,
        observability,
        start_time: Utc::now(),
    };

    let app = create_router(state);
    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Quanteon HTTP/REST/GraphQL/WS server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info!("Quanteon Server stopped gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) = signal::unix::signal(signal::unix::SignalKind::terminate()) {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => info!("Received Ctrl+C, shutting down"),
        _ = terminate => info!("Received SIGTERM, shutting down"),
    }
}
