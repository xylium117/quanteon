//! Centralized, validated server configuration.

use serde::Deserialize;
use std::fmt;

/// Deployment profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvironmentProfile {
    Development,
    Testing,
    Production,
}

impl Default for EnvironmentProfile {
    fn default() -> Self {
        Self::Development
    }
}

/// Authoritative server configuration loaded from environment and optional TOML file.
#[derive(Clone, Deserialize)]
pub struct ServerConfig {
    pub profile: EnvironmentProfile,
    pub host: String,
    pub port: u16,
    pub grpc_port: u16,
    pub cors_origins: Vec<String>,
    pub max_body_size: usize,
    pub request_timeout_secs: u64,
    pub enable_compression: bool,
    pub enable_swagger: bool,
    pub enable_redoc: bool,
    pub api_version: String,

    // Auth
    pub jwt_secret: Option<String>,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwt_jwks_url: Option<String>,
    pub allow_anonymous_dev: bool,

    // Rate limiting
    pub rate_limit_default_limit: u32,
    pub rate_limit_refill_rate: f64,
    pub rate_limit_burst: u32,
    pub redis_url: Option<String>,

    // Persistence
    pub database_url: Option<String>,

    // Background jobs
    pub max_concurrent_jobs: usize,
    pub job_timeout_secs: u64,
    pub job_retention_limit: usize,

    // Observability
    pub log_level: String,
}

impl fmt::Debug for ServerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerConfig")
            .field("profile", &self.profile)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("grpc_port", &self.grpc_port)
            .field("api_version", &self.api_version)
            .field(
                "jwt_secret",
                &self.jwt_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("redis_url", &self.redis_url.as_ref().map(|_| "[REDACTED]"))
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "[REDACTED]"),
            )
            .field("max_concurrent_jobs", &self.max_concurrent_jobs)
            .finish()
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            profile: EnvironmentProfile::Development,
            host: "0.0.0.0".to_string(),
            port: 8080,
            grpc_port: 50051,
            cors_origins: vec!["*".to_string()],
            max_body_size: 10 * 1024 * 1024,
            request_timeout_secs: 30,
            enable_compression: true,
            enable_swagger: true,
            enable_redoc: true,
            api_version: "v1".to_string(),
            jwt_secret: Some("quanteon-dev-secret-change-in-production".to_string()),
            jwt_issuer: "quanteon".to_string(),
            jwt_audience: "quanteon-api".to_string(),
            jwt_jwks_url: None,
            allow_anonymous_dev: true,
            rate_limit_default_limit: 1000,
            rate_limit_refill_rate: 100.0,
            rate_limit_burst: 200,
            redis_url: None,
            database_url: None,
            max_concurrent_jobs: 16,
            job_timeout_secs: 300,
            job_retention_limit: 1000,
            log_level: "info,quanteon_api=debug".to_string(),
        }
    }
}

impl ServerConfig {
    /// Load configuration from environment variables with sensible defaults.
    pub fn from_env() -> anyhow::Result<Self> {
        let mut cfg = Self::default();

        if let Ok(env) = std::env::var("QUANTEON_ENV") {
            cfg.profile = match env.to_lowercase().as_str() {
                "prod" | "production" => EnvironmentProfile::Production,
                "test" | "testing" => EnvironmentProfile::Testing,
                _ => EnvironmentProfile::Development,
            };
        }
        if let Ok(host) = std::env::var("HOST") {
            cfg.host = host;
        }
        if let Ok(port) = std::env::var("PORT") {
            cfg.port = port.parse()?;
        }
        if let Ok(grpc_port) = std::env::var("GRPC_PORT") {
            cfg.grpc_port = grpc_port.parse()?;
        }
        if let Ok(origins) = std::env::var("CORS_ORIGINS") {
            cfg.cors_origins = origins.split(',').map(|s| s.trim().to_string()).collect();
        }
        if let Ok(secret) = std::env::var("JWT_SECRET") {
            cfg.jwt_secret = Some(secret);
        }
        if let Ok(jwks) = std::env::var("JWT_JWKS_URL") {
            cfg.jwt_jwks_url = Some(jwks);
        }
        if let Ok(redis_url) = std::env::var("REDIS_URL") {
            if !redis_url.is_empty() {
                cfg.redis_url = Some(redis_url);
            }
        }
        if let Ok(db_url) = std::env::var("DATABASE_URL") {
            if !db_url.is_empty() {
                cfg.database_url = Some(db_url);
            }
        }
        if let Ok(log_level) = std::env::var("RUST_LOG") {
            cfg.log_level = log_level;
        }
        if cfg.profile == EnvironmentProfile::Production {
            cfg.allow_anonymous_dev = false;
        }

        cfg.validate()?;
        Ok(cfg)
    }

    /// Validate configuration invariants.
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.port == 0 {
            anyhow::bail!("HTTP port cannot be 0");
        }
        if self.max_body_size == 0 {
            anyhow::bail!("max_body_size must be > 0");
        }
        if self.request_timeout_secs == 0 {
            anyhow::bail!("request_timeout_secs must be > 0");
        }
        if self.max_concurrent_jobs == 0 {
            anyhow::bail!("max_concurrent_jobs must be > 0");
        }
        if self.profile == EnvironmentProfile::Production
            && self.jwt_secret.as_deref() == Some("quanteon-dev-secret-change-in-production")
            && self.jwt_jwks_url.is_none()
        {
            anyhow::bail!("Production profile requires a non-default JWT_SECRET or JWT_JWKS_URL");
        }
        Ok(())
    }
}
