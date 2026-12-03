//! Input validation and custom extractors for domain types

use crate::api::rest::error::ApiError;
use axum::{
    extract::{rejection::JsonRejection, FromRequest, Request},
    Json,
};
use serde::de::DeserializeOwned;
use validator::Validate;

/// Validated JSON extractor that returns Problem Details on validation failure
pub struct ValidatedJson<T>(pub T);

#[axum::async_trait]
impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|rejection| match rejection {
                JsonRejection::JsonDataError(e) => {
                    ApiError::BadRequest(format!("Invalid JSON: {}", e))
                }
                JsonRejection::JsonSyntaxError(e) => {
                    ApiError::BadRequest(format!("JSON syntax error: {}", e))
                }
                JsonRejection::MissingJsonContentType(_) => {
                    ApiError::BadRequest("Missing Content-Type: application/json".to_string())
                }
                JsonRejection::BytesRejection(e) => {
                    ApiError::BadRequest(format!("Body read error: {}", e))
                }
                _ => ApiError::BadRequest("Invalid request body".to_string()),
            })?;

        value.validate().map_err(ApiError::Validation)?;

        Ok(ValidatedJson(value))
    }
}

/// Validated query extractor
pub struct ValidatedQuery<T>(pub T);

#[axum::async_trait]
impl<T, S> axum::extract::FromRequestParts<S> for ValidatedQuery<T>
where
    T: DeserializeOwned + Validate + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let axum::extract::Query(value) =
            axum::extract::Query::<T>::from_request_parts(parts, state)
                .await
                .map_err(|e| ApiError::BadRequest(format!("Query parameter error: {}", e)))?;

        value.validate().map_err(ApiError::Validation)?;

        Ok(ValidatedQuery(value))
    }
}

/// Validated path extractor
pub struct ValidatedPath<T>(pub T);

#[axum::async_trait]
impl<T, S> FromRequest<S> for ValidatedPath<T>
where
    T: DeserializeOwned + Validate + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let axum::extract::Path(value) =
            axum::extract::Path::<T>::from_request(req, state)
                .await
                .map_err(|e| ApiError::BadRequest(format!("Path parameter error: {}", e)))?;

        value.validate().map_err(ApiError::Validation)?;

        Ok(ValidatedPath(value))
    }
}

/// Idempotency key header extractor
pub struct IdempotencyKey(pub String);

#[axum::async_trait]
impl<S> FromRequest<S> for IdempotencyKey
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &S) -> Result<Self, Self::Rejection> {
        let headers = req.headers();
        let key = headers
            .get("Idempotency-Key")
            .or_else(|| headers.get("idempotency-key"))
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        match key {
            Some(k) if !k.is_empty() => Ok(IdempotencyKey(k)),
            Some(_) => Err(ApiError::BadRequest(
                "Idempotency-Key header cannot be empty".to_string(),
            )),
            None => Err(ApiError::BadRequest(
                "Missing required Idempotency-Key header".to_string(),
            )),
        }
    }
}

/// Optional idempotency key extractor
pub struct OptionalIdempotencyKey(pub Option<String>);

#[axum::async_trait]
impl<S> FromRequest<S> for OptionalIdempotencyKey
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &S) -> Result<Self, Self::Rejection> {
        let headers = req.headers();
        let key = headers
            .get("Idempotency-Key")
            .or_else(|| headers.get("idempotency-key"))
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());

        Ok(OptionalIdempotencyKey(key))
    }
}

/// Request ID extractor (from header or generated)
pub struct RequestId(pub String);

#[axum::async_trait]
impl<S> FromRequest<S> for RequestId
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, _state: &S) -> Result<Self, Self::Rejection> {
        let headers = req.headers();
        let id = headers
            .get("X-Request-ID")
            .or_else(|| headers.get("x-request-id"))
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        Ok(RequestId(id))
    }
}

/// Pagination parameters
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct PaginationParams {
    /// Page number (1-indexed)
    #[validate(range(min = 1))]
    #[serde(default = "default_page")]
    #[schema(example = 1, minimum = 1)]
    pub page: u32,

    /// Items per page
    #[validate(range(min = 1, max = 1000))]
    #[serde(default = "default_per_page")]
    #[schema(example = 50, minimum = 1, maximum = 1000)]
    pub per_page: u32,
}

fn default_page() -> u32 {
    1
}
fn default_per_page() -> u32 {
    50
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            page: 1,
            per_page: 50,
        }
    }
}

/// Paginated response wrapper
#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct PaginatedResponse<T> {
    /// The items for this page
    pub items: Vec<T>,
    /// Current page number
    pub page: u32,
    /// Items per page
    pub per_page: u32,
    /// Total number of items
    pub total: u64,
    /// Total number of pages
    pub total_pages: u32,
    /// Whether there is a next page
    pub has_next: bool,
    /// Whether there is a previous page
    pub has_prev: bool,
}

impl<T> PaginatedResponse<T> {
    pub fn new(items: Vec<T>, page: u32, per_page: u32, total: u64) -> Self {
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;
        Self {
            items,
            page,
            per_page,
            total,
            total_pages,
            has_next: page < total_pages,
            has_prev: page > 1,
        }
    }
}

/// Sorting parameters
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct SortParams {
    /// Field to sort by
    #[schema(example = "created_at")]
    pub sort_by: Option<String>,

    /// Sort direction
    #[serde(default = "default_sort_order")]
    #[schema(example = "desc", default = "desc")]
    pub sort_order: SortOrder,
}

fn default_sort_order() -> SortOrder {
    SortOrder::Desc
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SortOrder {
    Asc,
    Desc,
}

impl Default for SortParams {
    fn default() -> Self {
        Self {
            sort_by: None,
            sort_order: SortOrder::Desc,
        }
    }
}

/// Time range parameters
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct TimeRangeParams {
    /// Start time (RFC3339)
    #[schema(example = "2024-01-01T00:00:00Z")]
    pub start: Option<chrono::DateTime<chrono::Utc>>,

    /// End time (RFC3339)
    #[schema(example = "2024-12-31T23:59:59Z")]
    pub end: Option<chrono::DateTime<chrono::Utc>>,
}

/// Distribution parameter validation
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct DistributionParamsRequest {
    /// Distribution name (e.g., "Normal", "LogNormal", "Beta")
    #[validate(length(min = 1, max = 100))]
    #[schema(example = "Normal")]
    pub name: String,

    /// Distribution parameters as JSON object
    #[schema(value_type = Object, example = json!({"mean": 0.0, "std_dev": 1.0}))]
    pub parameters: serde_json::Value,
}

/// Distribution fit request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct DistributionFitRequest {
    /// Data points to fit
    #[validate(length(min = 2))]
    #[schema(example = json!([1.0, 2.0, 3.0, 4.0, 5.0]))]
    pub data: Vec<f64>,

    /// Candidate distribution names to try
    #[validate(length(min = 1))]
    #[schema(example = json!(["Normal", "LogNormal", "Gamma"]))]
    pub candidates: Vec<String>,

    /// Fitting method
    #[serde(default = "default_fit_method")]
    #[schema(example = "mle", default = "mle")]
    pub method: FitMethod,
}

fn default_fit_method() -> FitMethod {
    FitMethod::MLE
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum FitMethod {
    MLE,
    MOM,
}

/// Distribution sample request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct DistributionSampleRequest {
    /// Distribution parameters
    #[serde(default)]
    #[schema(value_type = Object)]
    pub parameters: serde_json::Value,

    /// Number of samples to generate
    #[validate(range(min = 1, max = 1_000_000))]
    #[schema(example = 1000, minimum = 1, maximum = 1000000)]
    pub n: usize,

    /// Random seed for reproducibility
    #[schema(example = 42)]
    pub seed: Option<u64>,
}

/// Monte Carlo simulation request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct MonteCarloRequest {
    /// Number of simulation paths
    #[validate(range(min = 1, max = 10_000_000))]
    #[schema(example = 10000, minimum = 1, maximum = 10000000)]
    pub n_paths: usize,

    /// Number of time steps per path
    #[validate(range(min = 1, max = 10_000))]
    #[schema(example = 252, minimum = 1, maximum = 10000)]
    pub n_steps: usize,

    /// Initial value
    #[schema(example = 100.0)]
    pub initial_value: f64,

    /// Drift parameter
    #[schema(example = 0.05)]
    pub drift: f64,

    /// Volatility parameter
    #[validate(range(min = 0.0))]
    #[schema(example = 0.2)]
    pub volatility: f64,

    /// Time horizon (years)
    #[validate(range(min = 0.0))]
    #[schema(example = 1.0)]
    pub time_horizon: f64,

    /// Random seed for reproducibility
    #[schema(example = 42)]
    pub seed: Option<u64>,

    /// Whether to stream results via SSE
    #[serde(default)]
    #[schema(default = false)]
    pub stream: bool,
}

/// Analytical pricing request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct AnalyticalPricingRequest {
    /// Option type
    #[schema(example = "european_call")]
    pub option_type: OptionType,

    /// Underlying price
    #[validate(range(min = 0.0))]
    #[schema(example = 100.0)]
    pub spot: f64,

    /// Strike price
    #[validate(range(min = 0.0))]
    #[schema(example = 100.0)]
    pub strike: f64,

    /// Time to expiry (years)
    #[validate(range(min = 0.0))]
    #[schema(example = 1.0)]
    pub time_to_expiry: f64,

    /// Risk-free rate
    #[schema(example = 0.05)]
    pub risk_free_rate: f64,

    /// Volatility
    #[validate(range(min = 0.0))]
    #[schema(example = 0.2)]
    pub volatility: f64,

    /// Dividend yield
    #[serde(default)]
    #[schema(default = 0.0)]
    pub dividend_yield: f64,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum OptionType {
    EuropeanCall,
    EuropeanPut,
    AmericanCall,
    AmericanPut,
}

/// Greeks calculation request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct GreeksRequest {
    /// Option type
    #[schema(example = "european_call")]
    pub option_type: OptionType,

    /// Underlying price
    #[validate(range(min = 0.0))]
    #[schema(example = 100.0)]
    pub spot: f64,

    /// Strike price
    #[validate(range(min = 0.0))]
    #[schema(example = 100.0)]
    pub strike: f64,

    /// Time to expiry (years)
    #[validate(range(min = 0.0))]
    #[schema(example = 1.0)]
    pub time_to_expiry: f64,

    /// Risk-free rate
    #[schema(example = 0.05)]
    pub risk_free_rate: f64,

    /// Volatility
    #[validate(range(min = 0.0))]
    #[schema(example = 0.2)]
    pub volatility: f64,

    /// Dividend yield
    #[serde(default)]
    #[schema(default = 0.0)]
    pub dividend_yield: f64,

    /// Greeks to calculate
    #[validate(length(min = 1))]
    #[schema(example = json!(["delta", "gamma", "vega", "theta", "rho"]))]
    pub greeks: Vec<GreekType>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum GreekType {
    Delta,
    Gamma,
    Vega,
    Theta,
    Rho,
    Lambda,
    Vanna,
    Volga,
}

/// Market data bars request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct BarsRequest {
    /// Symbol(s) to fetch
    #[validate(length(min = 1))]
    #[schema(example = json!(["AAPL", "MSFT"]))]
    pub symbols: Vec<String>,

    /// Timeframe
    #[schema(example = "1d")]
    pub timeframe: Timeframe,

    /// Start time
    #[schema(example = "2024-01-01T00:00:00Z")]
    pub start: chrono::DateTime<chrono::Utc>,

    /// End time
    #[schema(example = "2024-12-31T23:59:59Z")]
    pub end: chrono::DateTime<chrono::Utc>,

    /// Adjustment type
    #[serde(default = "default_adjustment")]
    #[schema(example = "split", default = "split")]
    pub adjustment: Adjustment,
}

fn default_adjustment() -> Adjustment {
    Adjustment::Split
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Timeframe {
    Tick,
    Second,
    Minute,
    #[serde(rename = "5min")]
    Min5,
    #[serde(rename = "15min")]
    Min15,
    #[serde(rename = "30min")]
    Min30,
    Hour,
    #[serde(rename = "4hour")]
    Hour4,
    Day,
    Week,
    Month,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Adjustment {
    Raw,
    Split,
    Dividend,
    All,
}

/// Symbol search request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct SymbolSearchRequest {
    /// Search query
    #[validate(length(min = 1, max = 100))]
    #[schema(example = "AAPL")]
    pub query: String,

    /// Exchange filter
    #[schema(example = "NASDAQ")]
    pub exchange: Option<String>,

    /// Asset type filter
    #[schema(example = "equity")]
    pub asset_type: Option<String>,

    /// Maximum results
    #[validate(range(min = 1, max = 1000))]
    #[serde(default = "default_search_limit")]
    #[schema(example = 50, minimum = 1, maximum = 1000)]
    pub limit: usize,
}

fn default_search_limit() -> usize {
    50
}

/// Portfolio optimization request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct PortfolioOptimizeRequest {
    /// Expected returns for each asset
    #[validate(length(min = 2))]
    #[schema(example = json!([0.1, 0.15, 0.08]))]
    pub expected_returns: Vec<f64>,

    /// Covariance matrix (flattened row-major)
    #[validate(length(min = 4))]
    #[schema(example = json!([0.04, 0.01, 0.01, 0.04, 0.02, 0.01, 0.01, 0.02, 0.03]))]
    pub covariance_matrix: Vec<f64>,

    /// Number of assets (for matrix validation)
    #[validate(range(min = 2))]
    #[schema(example = 3)]
    pub n_assets: usize,

    /// Optimization objective
    #[serde(default = "default_objective")]
    #[schema(example = "max_sharpe", default = "max_sharpe")]
    pub objective: OptimizationObjective,

    /// Constraints
    #[serde(default)]
    pub constraints: PortfolioConstraints,

    /// Risk-free rate for Sharpe ratio
    #[schema(example = 0.02)]
    pub risk_free_rate: Option<f64>,
}

fn default_objective() -> OptimizationObjective {
    OptimizationObjective::MaxSharpe
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationObjective {
    MaxSharpe,
    MinVariance,
    MaxReturn,
    RiskParity,
    HRP,
    Custom,
}

#[derive(
    Debug,
    Clone,
    Default,
    serde::Deserialize,
    serde::Serialize,
    validator::Validate,
    utoipa::ToSchema,
)]
pub struct PortfolioConstraints {
    /// Minimum weight per asset
    #[validate(range(min = 0.0, max = 1.0))]
    #[serde(default)]
    #[schema(default = 0.0)]
    pub min_weight: f64,

    /// Maximum weight per asset
    #[validate(range(min = 0.0, max = 1.0))]
    #[serde(default = "default_max_weight")]
    #[schema(default = 1.0)]
    pub max_weight: f64,

    /// Target return (for max_sharpe with target)
    #[schema(example = 0.12)]
    pub target_return: Option<f64>,

    /// Target risk (for min_variance with target)
    #[schema(example = 0.15)]
    pub target_risk: Option<f64>,

    /// Sector/industry constraints
    #[serde(default)]
    pub sector_constraints: Vec<SectorConstraint>,
}

fn default_max_weight() -> f64 {
    1.0
}

#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct SectorConstraint {
    /// Sector name
    #[validate(length(min = 1))]
    #[schema(example = "Technology")]
    pub sector: String,

    /// Asset indices in this sector
    #[validate(length(min = 1))]
    #[schema(example = json!([0, 2]))]
    pub assets: Vec<usize>,

    /// Minimum allocation to sector
    #[validate(range(min = 0.0, max = 1.0))]
    #[serde(default)]
    #[schema(default = 0.0)]
    pub min_allocation: f64,

    /// Maximum allocation to sector
    #[validate(range(min = 0.0, max = 1.0))]
    #[serde(default = "default_max_allocation")]
    #[schema(default = 1.0)]
    pub max_allocation: f64,
}

fn default_max_allocation() -> f64 {
    1.0
}

/// Calibration job request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct CalibrationJobRequest {
    /// Model to calibrate
    #[validate(length(min = 1))]
    #[schema(example = "Heston")]
    pub model: String,

    /// Market data for calibration
    #[schema(value_type = Object)]
    pub market_data: serde_json::Value,

    /// Initial parameter guess
    #[schema(value_type = Object)]
    pub initial_params: Option<serde_json::Value>,

    /// Calibration method
    #[serde(default = "default_calibration_method")]
    #[schema(example = "least_squares", default = "least_squares")]
    pub method: CalibrationMethod,

    /// Optimization options
    #[serde(default)]
    pub options: CalibrationOptions,
}

fn default_calibration_method() -> CalibrationMethod {
    CalibrationMethod::LeastSquares
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationMethod {
    LeastSquares,
    MLE,
    Bayesian,
    MCMC,
}

#[derive(
    Debug,
    Clone,
    Default,
    serde::Deserialize,
    serde::Serialize,
    validator::Validate,
    utoipa::ToSchema,
)]
pub struct CalibrationOptions {
    /// Maximum iterations
    #[validate(range(min = 1, max = 10000))]
    #[serde(default = "default_max_iter")]
    #[schema(default = 100)]
    pub max_iter: usize,

    /// Convergence tolerance
    #[validate(range(min = 1e-12, max = 1e-3))]
    #[serde(default = "default_tolerance")]
    #[schema(default = 1e-6)]
    pub tolerance: f64,

    /// Number of MCMC samples (for Bayesian)
    #[validate(range(min = 100, max = 1_000_000))]
    #[serde(default = "default_mcmc_samples")]
    #[schema(default = 10000)]
    pub mcmc_samples: usize,

    /// Number of chains (for MCMC)
    #[validate(range(min = 1, max = 16))]
    #[serde(default = "default_chains")]
    #[schema(default = 4)]
    pub chains: usize,
}

fn default_max_iter() -> usize {
    100
}
fn default_tolerance() -> f64 {
    1e-6
}
fn default_mcmc_samples() -> usize {
    10000
}
fn default_chains() -> usize {
    4
}

/// Visualization render request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct VizRenderRequest {
    /// Chart type
    #[validate(length(min = 1))]
    #[schema(example = "distribution")]
    pub chart_type: String,

    /// Data for the chart
    #[schema(value_type = Object)]
    pub data: serde_json::Value,

    /// Chart options
    #[serde(default)]
    #[schema(value_type = Object)]
    pub options: serde_json::Value,

    /// Output format
    #[serde(default = "default_output_format")]
    #[schema(example = "json", default = "json")]
    pub format: OutputFormat,
}

fn default_output_format() -> OutputFormat {
    OutputFormat::Json
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Json,
    Png,
    Svg,
    Html,
    Pdf,
}

/// Backtest submission request
#[derive(
    Debug, Clone, serde::Deserialize, serde::Serialize, validator::Validate, utoipa::ToSchema,
)]
pub struct BacktestSubmitRequest {
    /// Strategy configuration
    #[schema(value_type = Object)]
    pub strategy: serde_json::Value,

    /// Universe of symbols
    #[validate(length(min = 1))]
    #[schema(example = json!(["AAPL", "MSFT", "GOOGL"]))]
    pub universe: Vec<String>,

    /// Start date
    #[schema(example = "2023-01-01")]
    pub start_date: chrono::NaiveDate,

    /// End date
    #[schema(example = "2023-12-31")]
    pub end_date: chrono::NaiveDate,

    /// Initial capital
    #[validate(range(min = 1.0))]
    #[schema(example = 100000.0)]
    pub initial_capital: f64,

    /// Commission per trade
    #[serde(default)]
    #[schema(default = 0.0)]
    pub commission: f64,

    /// Slippage model
    #[serde(default)]
    #[schema(value_type = Object)]
    pub slippage: serde_json::Value,
}
