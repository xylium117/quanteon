//! Quanteon API Layer
//!
//! REST/gRPC/GraphQL API for quantitative finance operations

mod api;

use std::sync::Arc;
use std::time::Duration;

use axum::Server;
use tokio::signal;
use tracing::{info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use api::rest::{create_router, AppState, ApiConfig};
use api::auth::{AuthService, AuthConfig, JwtConfig, ApiKeyConfig};
use api::rate_limit::{TokenBucketLimiter, CostModel};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    init_tracing();

    // Load configuration
    let config = load_config().await?;

    // Initialize authentication
    let auth_config = AuthConfig {
        jwt: JwtConfig {
            issuer: "quanteon".to_string(),
            audience: "quanteon-api".to_string(),
            jwks_url: "https://auth.quanteon.example.com/.well-known/jwks.json".to_string(),
            algorithm: jsonwebtoken::Algorithm::RS256,
            leeway: Duration::from_secs(60),
        },
        api_keys: ApiKeyConfig {
            prefix_live: "qnt_live_".to_string(),
            prefix_test: "qnt_test_".to_string(),
            hash_cost: 12,
            default_scopes: vec!["read".to_string(), "write".to_string()],
        },
        oauth2: None,
    };
    let auth_service = AuthService::new(auth_config);

    // Initialize rate limiter
    let cost_model = CostModel::new();
    let rate_limiter = Arc::new(TokenBucketLimiter::new(
        config.rate_limit_default_limit,
        config.rate_limit_refill_rate,
        config.rate_limit_burst,
    ));

    // Create application state
    let state = AppState {
        config: Arc::new(config),
        jwt_auth: auth_service.jwt_auth().clone(),
        api_key_auth: auth_service.api_key_auth().clone(),
        rate_limiter,
    };

    // Create router
    let app = create_router(state);

    // Start server
    let addr = format!("{}:{}", state.config.host, state.config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Server listening on {}", addr);

    // Graceful shutdown
    let server = Server::from_tcp(listener.into_std()?)?
        .serve(app.into_make_service())
        .with_graceful_shutdown(shutdown_signal());

    if let Err(e) = server.await {
        warn!("Server error: {}", e);
    }

    info!("Server stopped");
    Ok(())
}

fn init_tracing() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info,quanteon=debug".to_string())
        ))
        .with(tracing_subscriber::fmt::layer()
            .json()
            .with_current_span(true)
            .with_span_list(true))
        .init();
}

async fn load_config() -> anyhow::Result<ApiConfig> {
    // In a real implementation, load from config file/env vars
    // For now, return defaults with some customization
    Ok(ApiConfig {
        host: std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
        port: std::env::var("PORT").unwrap_or_else(|_| "8080".to_string()).parse()?,
        cors_origins: vec!["*".to_string()],
        max_body_size: 10 * 1024 * 1024,
        request_timeout_secs: 30,
        enable_compression: true,
        enable_swagger: true,
        enable_redoc: true,
        api_version: "v1".to_string(),
        rate_limit_default_limit: 1000,
        rate_limit_refill_rate: 100.0,
        rate_limit_burst: 200,
    })
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, shutting down...");
        }
        _ = terminate => {
            info!("Received SIGTERM, shutting down...");
        }
    }
}