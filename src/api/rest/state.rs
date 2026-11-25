//! Application state for the REST API

use axum::extract::FromRef;
use redis::Client as RedisClient;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;
use jsonwebtoken::{EncodingKey, DecodingKey, Validation, Algorithm};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::api::rest::error::ApiError;

/// JWT authentication service
#[derive(Clone)]
pub struct AuthService {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    validation: Validation,
    issuer: String,
    audience: String,
}

impl AuthService {
    pub fn new(
        private_key: &str,
        public_key: &str,
        issuer: String,
        audience: String,
    ) -> Result<Self, ApiError> {
        let encoding_key = EncodingKey::from_rsa_pem(private_key.as_bytes())
            .map_err(|e| ApiError::Internal(format!("Invalid private key: {}", e)))?;
        let decoding_key = DecodingKey::from_rsa_pem(public_key.as_bytes())
            .map_err(|e| ApiError::Internal(format!("Invalid public key: {}", e)))?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[issuer.clone()]);
        validation.set_audience(&[audience.clone()]);
        validation.validate_exp = true;

        Ok(Self {
            encoding_key,
            decoding_key,
            validation,
            issuer,
            audience,
        })
    }

    /// Create a new access token
    pub fn create_token(
        &self,
        user_id: &str,
        email: Option<String>,
        roles: Vec<String>,
        scopes: Vec<String>,
        tenant_id: Option<String>,
        ttl: chrono::Duration,
    ) -> Result<String, ApiError> {
        let now = Utc::now();
        let exp = now + ttl;

        let claims = crate::api::rest::middleware::Claims {
            sub: user_id.to_string(),
            email,
            roles,
            scopes,
            tenant_id,
            exp: exp.timestamp() as usize,
            iat: now.timestamp() as usize,
        };

        jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &self.encoding_key)
            .map_err(|e| ApiError::Internal(format!("Token creation failed: {}", e)))
    }

    /// Verify and decode a token
    pub async fn verify_token(&self, token: &str) -> Result<crate::api::rest::middleware::Claims, ApiError> {
        let token_data = jsonwebtoken::decode::<crate::api::rest::middleware::Claims>(
            token,
            &self.decoding_key,
            &self.validation,
        ).map_err(|e| ApiError::Unauthorized(format!("Invalid token: {}", e)))?;

        Ok(token_data.claims)
    }

    /// Create a refresh token (longer lived, minimal claims)
    pub fn create_refresh_token(&self, user_id: &str, ttl: chrono::Duration) -> Result<String, ApiError> {
        let now = Utc::now();
        let exp = now + ttl;

        let claims = serde_json::json!({
            "sub": user_id,
            "type": "refresh",
            "exp": exp.timestamp(),
            "iat": now.timestamp(),
        });

        jsonwebtoken::encode(&jsonwebtoken::Header::default(), &claims, &self.encoding_key)
            .map_err(|e| ApiError::Internal(format!("Refresh token creation failed: {}", e)))
    }
}

/// Cache service using Redis
#[derive(Clone)]
pub struct CacheService {
    client: RedisClient,
    default_ttl: Duration,
}

impl CacheService {
    pub fn new(redis_url: &str, default_ttl: Duration) -> Result<Self, ApiError> {
        let client = RedisClient::open(redis_url)
            .map_err(|e| ApiError::Internal(format!("Redis connection failed: {}", e)))?;
        Ok(Self { client, default_ttl })
    }

    /// Get a value from cache
    pub async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, ApiError> {
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        let value: Option<Vec<u8>> = redis::cmd("GET").arg(key).query_async(&mut conn).await?;
        Ok(value)
    }

    /// Set a value in cache
    pub async fn set(&self, key: &str, value: &[u8], ttl: Duration) -> Result<(), ApiError> {
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        redis::cmd("SETEX")
            .arg(key)
            .arg(ttl.as_secs())
            .arg(value)
            .query_async(&mut conn)
            .await?;
        Ok(())
    }

    /// Delete a value from cache
    pub async fn delete(&self, key: &str) -> Result<(), ApiError> {
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        redis::cmd("DEL").arg(key).query_async(&mut conn).await?;
        Ok(())
    }

    /// Check if key exists
    pub async fn exists(&self, key: &str) -> Result<bool, ApiError> {
        let mut conn = self.client.get_multiplexed_async_connection().await?;
        let exists: bool = redis::cmd("EXISTS").arg(key).query_async(&mut conn).await?;
        Ok(exists)
    }
}

/// Configuration for the API
#[derive(Clone, Debug, serde::Deserialize)]
pub struct ApiConfig {
    pub host: String,
    pub port: u16,
    pub workers: usize,
    pub jwt_private_key: String,
    pub jwt_public_key: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub jwt_access_ttl_minutes: i64,
    pub jwt_refresh_ttl_days: i64,
    pub redis_url: String,
    pub database_url: String,
    pub cors_origins: Vec<String>,
    pub rate_limit_rpm: u32,
    pub rate_limit_burst: u32,
    pub request_timeout_secs: u64,
    pub body_limit_mb: usize,
    pub log_level: String,
}

/// Application state shared across all handlers
#[derive(Clone, FromRef)]
pub struct AppState {
    pub config: Arc<ApiConfig>,
    pub auth: Arc<AuthService>,
    pub cache: Arc<CacheService>,
    pub db: Arc<PgPool>,
    pub start_time: DateTime<Utc>,
    // Service clients for other modules
    pub distribution_service: Arc<DistributionService>,
    pub compute_service: Arc<ComputeService>,
    pub data_service: Arc<DataService>,
    pub portfolio_service: Arc<PortfolioService>,
    pub calibration_service: Arc<CalibrationService>,
    pub viz_service: Arc<VizService>,
    pub backtest_service: Arc<BacktestService>,
}

/// Distribution service interface
#[derive(Clone)]
pub struct DistributionService {
    // In a real implementation, this would wrap the quanteon-core distributions
}

impl DistributionService {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn list_distributions(&self) -> Result<Vec<DistributionInfo>, ApiError> {
        // Return list of available distributions
        Ok(vec![
            DistributionInfo {
                name: "Normal".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "mean": {"type": "number", "description": "Mean (location)"},
                    "std_dev": {"type": "number", "description": "Standard deviation (scale)", "minimum": 0}
                }),
                description: "Normal (Gaussian) distribution".to_string(),
            },
            DistributionInfo {
                name: "LogNormal".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "mean": {"type": "number", "description": "Log-mean"},
                    "std_dev": {"type": "number", "description": "Log-standard deviation", "minimum": 0}
                }),
                description: "Log-normal distribution".to_string(),
            },
            DistributionInfo {
                name: "Beta".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "alpha": {"type": "number", "description": "Shape parameter α", "minimum": 0},
                    "beta": {"type": "number", "description": "Shape parameter β", "minimum": 0}
                }),
                description: "Beta distribution".to_string(),
            },
            DistributionInfo {
                name: "Gamma".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "shape": {"type": "number", "description": "Shape parameter k", "minimum": 0},
                    "scale": {"type": "number", "description": "Scale parameter θ", "minimum": 0}
                }),
                description: "Gamma distribution".to_string(),
            },
            DistributionInfo {
                name: "StudentT".to_string(),
                category: "Continuous".to_string(),
                parameters: serde_json::json!({
                    "df": {"type": "number", "description": "Degrees of freedom", "minimum": 1},
                    "loc": {"type": "number", "description": "Location parameter"},
                    "scale": {"type": "number", "description": "Scale parameter", "minimum": 0}
                }),
                description: "Student's t-distribution".to_string(),
            },
        ])
    }

    pub async fn get_distribution(&self, name: &str) -> Result<Option<DistributionInfo>, ApiError> {
        let distributions = self.list_distributions().await?;
        Ok(distributions.into_iter().find(|d| d.name.eq_ignore_ascii_case(name)))
    }

    pub async fn fit_distribution(
        &self,
        data: &[f64],
        candidates: &[String],
        method: crate::api::rest::validation::FitMethod,
    ) -> Result<FitResult, ApiError> {
        // Placeholder - would call quanteon-core MLE fitting
        Ok(FitResult {
            distribution: candidates.first().cloned().unwrap_or_default(),
            parameters: serde_json::json!({}),
            log_likelihood: 0.0,
            aic: 0.0,
            bic: 0.0,
            method: format!("{:?}", method),
            goodness_of_fit: GoodnessOfFit {
                ks_statistic: 0.0,
                ks_p_value: 1.0,
                ad_statistic: 0.0,
                ad_p_value: 1.0,
            },
        })
    }

    pub async fn sample(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        n: usize,
        seed: Option<u64>,
    ) -> Result<Vec<f64>, ApiError> {
        // Placeholder - would call quanteon-core sampling
        Ok(vec![0.0; n])
    }

    pub async fn pdf(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        x: f64,
    ) -> Result<f64, ApiError> {
        // Placeholder
        Ok(0.0)
    }

    pub async fn cdf(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        x: f64,
    ) -> Result<f64, ApiError> {
        // Placeholder
        Ok(0.0)
    }

    pub async fn quantile(
        &self,
        name: &str,
        parameters: &serde_json::Value,
        p: f64,
    ) -> Result<f64, ApiError> {
        // Placeholder
        Ok(0.0)
    }
}

/// Compute service interface
#[derive(Clone)]
pub struct ComputeService {}

impl ComputeService {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn monte_carlo(
        &self,
        request: crate::api::rest::validation::MonteCarloRequest,
    ) -> Result<MonteCarloResult, ApiError> {
        // Placeholder - would run actual Monte Carlo
        Ok(MonteCarloResult {
            paths: vec![],
            statistics: MonteCarloStatistics {
                mean: 0.0,
                std_dev: 0.0,
                min: 0.0,
                max: 0.0,
                percentiles: vec![],
            },
        })
    }

    pub async fn monte_carlo_stream(
        &self,
        request: crate::api::rest::validation::MonteCarloRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<MonteCarloChunk, ApiError>>, ApiError> {
        // Placeholder for streaming
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        tokio::spawn(async move {
            // Simulate streaming
            for i in 0..10 {
                let _ = tx.send(Ok(MonteCarloChunk {
                    path_index: i,
                    values: vec![100.0; request.n_steps],
                })).await;
            }
        });
        Ok(rx)
    }

    pub async fn analytical_price(
        &self,
        request: crate::api::rest::validation::AnalyticalPricingRequest,
    ) -> Result<PricingResult, ApiError> {
        // Placeholder
        Ok(PricingResult {
            price: 0.0,
            greeks: None,
        })
    }

    pub async fn greeks(
        &self,
        request: crate::api::rest::validation::GreeksRequest,
    ) -> Result<GreeksResult, ApiError> {
        // Placeholder
        Ok(GreeksResult {
            greeks: std::collections::HashMap::new(),
        })
    }
}

/// Market data service interface
#[derive(Clone)]
pub struct DataService {}

impl DataService {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn get_bars(
        &self,
        request: crate::api::rest::validation::BarsRequest,
    ) -> Result<Vec<BarData>, ApiError> {
        // Placeholder
        Ok(vec![])
    }

    pub async fn get_ticks(
        &self,
        symbols: Vec<String>,
        start: chrono::DateTime<Utc>,
        end: chrono::DateTime<Utc>,
    ) -> Result<Vec<TickData>, ApiError> {
        // Placeholder
        Ok(vec![])
    }

    pub async fn search_symbols(
        &self,
        request: crate::api::rest::validation::SymbolSearchRequest,
    ) -> Result<Vec<SymbolInfo>, ApiError> {
        // Placeholder
        Ok(vec![])
    }

    pub async fn get_provider_status(&self) -> Result<ProviderStatus, ApiError> {
        // Placeholder
        Ok(ProviderStatus {
            providers: vec![],
        })
    }
}

/// Portfolio service interface
#[derive(Clone)]
pub struct PortfolioService {}

impl PortfolioService {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn optimize(
        &self,
        request: crate::api::rest::validation::PortfolioOptimizeRequest,
    ) -> Result<OptimizationResult, ApiError> {
        // Placeholder
        Ok(OptimizationResult {
            weights: vec![],
            expected_return: 0.0,
            expected_risk: 0.0,
            sharpe_ratio: 0.0,
            objective_value: 0.0,
        })
    }

    pub async fn risk_metrics(
        &self,
        weights: Vec<f64>,
        covariance_matrix: Vec<f64>,
        n_assets: usize,
    ) -> Result<RiskMetricsResult, ApiError> {
        // Placeholder
        Ok(RiskMetricsResult {
            portfolio_variance: 0.0,
            portfolio_volatility: 0.0,
            var_95: 0.0,
            cvar_95: 0.0,
            marginal_var: vec![],
            component_var: vec![],
        })
    }
}

/// Calibration service interface
#[derive(Clone)]
pub struct CalibrationService {
    jobs: Arc<RwLock<HashMap<String, CalibrationJob>>>,
}

impl CalibrationService {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn submit_job(
        &self,
        request: crate::api::rest::validation::CalibrationJobRequest,
    ) -> Result<CalibrationJobResponse, ApiError> {
        let job_id = Uuid::now_v7().to_string();
        let job = CalibrationJob {
            id: job_id.clone(),
            model: request.model,
            status: CalibrationStatus::Pending,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            progress: 0.0,
            result: None,
            error: None,
        };

        self.jobs.write().await.insert(job_id.clone(), job);

        // In real implementation, spawn background task
        // tokio::spawn(run_calibration(job_id, request, self.jobs.clone()));

        Ok(CalibrationJobResponse {
            job_id,
            status: CalibrationStatus::Pending,
            message: "Calibration job submitted".to_string(),
        })
    }

    pub async fn get_job_status(&self, job_id: &str) -> Result<Option<CalibrationJob>, ApiError> {
        Ok(self.jobs.read().await.get(job_id).cloned())
    }

    pub async fn get_job_result(&self, job_id: &str) -> Result<Option<CalibrationResult>, ApiError> {
        let jobs = self.jobs.read().await;
        Ok(jobs.get(job_id).and_then(|j| j.result.clone()))
    }

    pub async fn list_jobs(
        &self,
        status: Option<CalibrationStatus>,
        limit: usize,
    ) -> Result<Vec<CalibrationJob>, ApiError> {
        let jobs = self.jobs.read().await;
        let mut result: Vec<_> = jobs.values().cloned().collect();

        if let Some(s) = status {
            result.retain(|j| j.status == s);
        }

        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        result.truncate(limit);
        Ok(result)
    }
}

/// Visualization service interface
#[derive(Clone)]
pub struct VizService {}

impl VizService {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn render_chart(
        &self,
        request: crate::api::rest::validation::VizRenderRequest,
    ) -> Result<VizRenderResult, ApiError> {
        // Placeholder
        Ok(VizRenderResult {
            config: serde_json::json!({}),
            format: request.format,
        })
    }

    pub async fn list_templates(&self) -> Result<Vec<ChartTemplate>, ApiError> {
        // Placeholder
        Ok(vec![])
    }

    pub async fn get_template(&self, name: &str) -> Result<Option<ChartTemplate>, ApiError> {
        // Placeholder
        Ok(None)
    }
}

/// Backtest service interface
#[derive(Clone)]
pub struct BacktestService {
    jobs: Arc<RwLock<HashMap<String, BacktestJob>>>,
}

impl BacktestService {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn submit_backtest(
        &self,
        request: crate::api::rest::validation::BacktestSubmitRequest,
    ) -> Result<BacktestJobResponse, ApiError> {
        let job_id = Uuid::now_v7().to_string();
        let job = BacktestJob {
            id: job_id.clone(),
            strategy: request.strategy,
            universe: request.universe,
            start_date: request.start_date,
            end_date: request.end_date,
            status: BacktestStatus::Pending,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            progress: 0.0,
            result: None,
            error: None,
        };

        self.jobs.write().await.insert(job_id.clone(), job);

        // In real implementation, spawn background task
        // tokio::spawn(run_backtest(job_id, request, self.jobs.clone()));

        Ok(BacktestJobResponse {
            job_id,
            status: BacktestStatus::Pending,
            message: "Backtest job submitted".to_string(),
        })
    }

    pub async fn get_job_status(&self, job_id: &str) -> Result<Option<BacktestJob>, ApiError> {
        Ok(self.jobs.read().await.get(job_id).cloned())
    }

    pub async fn get_job_result(&self, job_id: &str) -> Result<Option<BacktestResult>, ApiError> {
        let jobs = self.jobs.read().await;
        Ok(jobs.get(job_id).and_then(|j| j.result.clone()))
    }

    pub async fn list_jobs(
        &self,
        status: Option<BacktestStatus>,
        limit: usize,
    ) -> Result<Vec<BacktestJob>, ApiError> {
        let jobs = self.jobs.read().await;
        let mut result: Vec<_> = jobs.values().cloned().collect();

        if let Some(s) = status {
            result.retain(|j| j.status == s);
        }

        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        result.truncate(limit);
        Ok(result)
    }
}

// Data structures

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct DistributionInfo {
    pub name: String,
    pub category: String,
    pub parameters: serde_json::Value,
    pub description: String,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct FitResult {
    pub distribution: String,
    pub parameters: serde_json::Value,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub method: String,
    pub goodness_of_fit: GoodnessOfFit,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct GoodnessOfFit {
    pub ks_statistic: f64,
    pub ks_p_value: f64,
    pub ad_statistic: f64,
    pub ad_p_value: f64,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct MonteCarloResult {
    pub paths: Vec<Vec<f64>>,
    pub statistics: MonteCarloStatistics,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct MonteCarloStatistics {
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub percentiles: Vec<Percentile>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Percentile {
    pub percentile: f64,
    pub value: f64,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct MonteCarloChunk {
    pub path_index: usize,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct PricingResult {
    pub price: f64,
    pub greeks: Option<std::collections::HashMap<String, f64>>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct GreeksResult {
    pub greeks: std::collections::HashMap<String, f64>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct BarData {
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub adjusted_close: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct TickData {
    pub symbol: String,
    pub timestamp: DateTime<Utc>,
    pub price: f64,
    pub size: f64,
    pub side: Option<String>, // "buy" or "sell"
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct SymbolInfo {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    pub asset_type: String,
    pub currency: String,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProviderStatus {
    pub providers: Vec<ProviderInfo>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ProviderInfo {
    pub name: String,
    pub status: String, // "healthy", "degraded", "down"
    pub latency_ms: Option<u64>,
    pub last_update: DateTime<Utc>,
    pub symbols_count: usize,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct OptimizationResult {
    pub weights: Vec<f64>,
    pub expected_return: f64,
    pub expected_risk: f64,
    pub sharpe_ratio: f64,
    pub objective_value: f64,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct RiskMetricsResult {
    pub portfolio_variance: f64,
    pub portfolio_volatility: f64,
    pub var_95: f64,
    pub cvar_95: f64,
    pub marginal_var: Vec<f64>,
    pub component_var: Vec<f64>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct CalibrationJobResponse {
    pub job_id: String,
    pub status: CalibrationStatus,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct CalibrationJob {
    pub id: String,
    pub model: String,
    pub status: CalibrationStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub progress: f64,
    pub result: Option<CalibrationResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct CalibrationResult {
    pub parameters: serde_json::Value,
    pub standard_errors: Option<serde_json::Value>,
    pub covariance_matrix: Option<serde_json::Value>,
    pub log_likelihood: f64,
    pub aic: f64,
    pub bic: f64,
    pub diagnostics: CalibrationDiagnostics,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct CalibrationDiagnostics {
    pub convergence: bool,
    pub iterations: usize,
    pub gradient_norm: f64,
    pub hessian_eigenvalues: Vec<f64>,
    pub mcmc_diagnostics: Option<MCMCDiagnostics>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct MCMCDiagnostics {
    pub r_hat: Vec<f64>,
    pub ess: Vec<f64>,
    pub trace_plots: Vec<String>, // URLs to trace plots
    pub autocorrelation: Vec<f64>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct VizRenderResult {
    pub config: serde_json::Value,
    pub format: crate::api::rest::validation::OutputFormat,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct ChartTemplate {
    pub name: String,
    pub description: String,
    pub chart_type: String,
    pub default_options: serde_json::Value,
    pub required_data_fields: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct BacktestJobResponse {
    pub job_id: String,
    pub status: BacktestStatus,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BacktestStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct BacktestJob {
    pub id: String,
    pub strategy: serde_json::Value,
    pub universe: Vec<String>,
    pub start_date: chrono::NaiveDate,
    pub end_date: chrono::NaiveDate,
    pub status: BacktestStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub progress: f64,
    pub result: Option<BacktestResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct BacktestResult {
    pub equity_curve: Vec<EquityPoint>,
    pub trades: Vec<Trade>,
    pub metrics: BacktestMetrics,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct EquityPoint {
    pub date: chrono::NaiveDate,
    pub equity: f64,
    pub drawdown: f64,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct Trade {
    pub symbol: String,
    pub side: String, // "buy" or "sell"
    pub quantity: f64,
    pub price: f64,
    pub timestamp: DateTime<Utc>,
    pub commission: f64,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct BacktestMetrics {
    pub total_return: f64,
    pub annualized_return: f64,
    pub volatility: f64,
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub max_drawdown: f64,
    pub calmar_ratio: f64,
    pub win_rate: f64,
    pub profit_factor: f64,
    pub total_trades: usize,
}

use std::collections::HashMap;
use std::time::Duration;