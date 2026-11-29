//! Configuration for data providers.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use crate::error::DataError;
use crate::types::Timeframe;

/// Main configuration for the data ingestion layer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataConfig {
    /// Provider configurations.
    pub providers: HashMap<String, ProviderConfig>,
    /// Default provider to use.
    pub default_provider: Option<String>,
    /// Storage configuration.
    pub storage: StorageConfig,
    /// Validation configuration.
    pub validation: ValidationConfig,
    /// Global rate limit (requests per second).
    pub global_rate_limit: Option<u32>,
    /// Request timeout in seconds.
    pub request_timeout_secs: u64,
    /// Maximum retry attempts.
    pub max_retries: u32,
    /// Retry base delay in milliseconds.
    pub retry_base_delay_ms: u64,
    /// Maximum retry delay in milliseconds.
    pub retry_max_delay_ms: u64,
}

impl Default for DataConfig {
    fn default() -> Self {
        let mut providers = HashMap::new();
        providers.insert("yahoo".to_string(), ProviderConfig::yahoo_default());
        providers.insert(
            "alpha_vantage".to_string(),
            ProviderConfig::alpha_vantage_default(),
        );
        providers.insert("polygon".to_string(), ProviderConfig::polygon_default());
        providers.insert("ibkr".to_string(), ProviderConfig::ibkr_default());
        providers.insert(
            "twelve_data".to_string(),
            ProviderConfig::twelve_data_default(),
        );
        providers.insert("binance".to_string(), ProviderConfig::binance_default());
        providers.insert("coinbase".to_string(), ProviderConfig::coinbase_default());
        providers.insert("mock".to_string(), ProviderConfig::mock_default());

        Self {
            providers,
            default_provider: Some("yahoo".to_string()),
            storage: StorageConfig::default(),
            validation: ValidationConfig::default(),
            global_rate_limit: None,
            request_timeout_secs: 30,
            max_retries: 3,
            retry_base_delay_ms: 100,
            retry_max_delay_ms: 10000,
        }
    }
}

impl DataConfig {
    /// Load configuration from file.
    pub fn from_file(path: &str) -> Result<Self, DataError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| DataError::ConfigError(format!("Failed to read config file: {}", e)))?;
        let config: Self = toml::from_str(&content)
            .map_err(|e| DataError::ConfigError(format!("Failed to parse config: {}", e)))?;
        Ok(config)
    }

    /// Get provider config by name.
    pub fn get_provider(&self, name: &str) -> Option<&ProviderConfig> {
        self.providers.get(name)
    }

    /// Get mutable provider config by name.
    pub fn get_provider_mut(&mut self, name: &str) -> Option<&mut ProviderConfig> {
        self.providers.get_mut(name)
    }
}

/// Provider-specific configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "config")]
pub enum ProviderConfig {
    /// Yahoo Finance provider.
    Yahoo(YahooConfig),
    /// Alpha Vantage provider.
    AlphaVantage(AlphaVantageConfig),
    /// Polygon.io provider.
    Polygon(PolygonConfig),
    /// Interactive Brokers provider.
    Ibkr(IbkrConfig),
    /// Twelve Data provider.
    TwelveData(TwelveDataConfig),
    /// Binance provider.
    Binance(BinanceConfig),
    /// Coinbase provider.
    Coinbase(CoinbaseConfig),
    /// Mock provider for testing.
    Mock(MockConfig),
}

impl ProviderConfig {
    /// Get the provider type name.
    pub fn provider_type(&self) -> &'static str {
        match self {
            Self::Yahoo(_) => "yahoo",
            Self::AlphaVantage(_) => "alpha_vantage",
            Self::Polygon(_) => "polygon",
            Self::Ibkr(_) => "ibkr",
            Self::TwelveData(_) => "twelve_data",
            Self::Binance(_) => "binance",
            Self::Coinbase(_) => "coinbase",
            Self::Mock(_) => "mock",
        }
    }

    /// Get default Yahoo config.
    pub fn yahoo_default() -> Self {
        Self::Yahoo(YahooConfig::default())
    }

    /// Get default Alpha Vantage config.
    pub fn alpha_vantage_default() -> Self {
        Self::AlphaVantage(AlphaVantageConfig::default())
    }

    /// Get default Polygon config.
    pub fn polygon_default() -> Self {
        Self::Polygon(PolygonConfig::default())
    }

    /// Get default IBKR config.
    pub fn ibkr_default() -> Self {
        Self::Ibkr(IbkrConfig::default())
    }

    /// Get default Twelve Data config.
    pub fn twelve_data_default() -> Self {
        Self::TwelveData(TwelveDataConfig::default())
    }

    /// Get default Binance config.
    pub fn binance_default() -> Self {
        Self::Binance(BinanceConfig::default())
    }

    /// Get default Coinbase config.
    pub fn coinbase_default() -> Self {
        Self::Coinbase(CoinbaseConfig::default())
    }

    /// Get default Mock config.
    pub fn mock_default() -> Self {
        Self::Mock(MockConfig::default())
    }
}

/// Yahoo Finance configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YahooConfig {
    /// Base URL for API.
    #[serde(default = "default_yahoo_base_url")]
    pub base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// User agent string.
    #[serde(default = "default_user_agent")]
    pub user_agent: String,
    /// Enable auto-adjust for splits/dividends.
    #[serde(default = "default_true")]
    pub auto_adjust: bool,
    /// Include pre/post market data.
    #[serde(default)]
    pub include_pre_post: bool,
    /// Rate limit (requests per minute).
    #[serde(default = "default_yahoo_rate_limit")]
    pub rate_limit_per_minute: u32,
}

fn default_yahoo_base_url() -> String {
    "https://query1.finance.yahoo.com".to_string()
}

fn default_timeout() -> u64 {
    30
}

fn default_user_agent() -> String {
    "qdata/0.1.0".to_string()
}

fn default_true() -> bool {
    true
}

fn default_yahoo_rate_limit() -> u32 {
    2000
}

impl Default for YahooConfig {
    fn default() -> Self {
        Self {
            base_url: default_yahoo_base_url(),
            timeout_secs: default_timeout(),
            user_agent: default_user_agent(),
            auto_adjust: default_true(),
            include_pre_post: false,
            rate_limit_per_minute: default_yahoo_rate_limit(),
        }
    }
}

/// Alpha Vantage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlphaVantageConfig {
    /// API key (required).
    pub api_key: String,
    /// Base URL for API.
    #[serde(default = "default_av_base_url")]
    pub base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Rate limit for free tier (requests per minute).
    #[serde(default = "default_av_free_rate_limit")]
    pub free_rate_limit_per_minute: u32,
    /// Rate limit for premium tier (requests per minute).
    #[serde(default = "default_av_premium_rate_limit")]
    pub premium_rate_limit_per_minute: u32,
    /// Whether using premium tier.
    #[serde(default)]
    pub premium: bool,
    /// Output size (compact/full).
    #[serde(default = "default_av_output_size")]
    pub output_size: String,
}

fn default_av_base_url() -> String {
    "https://www.alphavantage.co".to_string()
}

fn default_av_free_rate_limit() -> u32 {
    5
}

fn default_av_premium_rate_limit() -> u32 {
    1200
}

fn default_av_output_size() -> String {
    "compact".to_string()
}

impl Default for AlphaVantageConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: default_av_base_url(),
            timeout_secs: default_timeout(),
            free_rate_limit_per_minute: default_av_free_rate_limit(),
            premium_rate_limit_per_minute: default_av_premium_rate_limit(),
            premium: false,
            output_size: default_av_output_size(),
        }
    }
}

/// Polygon.io configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolygonConfig {
    /// API key (required).
    pub api_key: String,
    /// Base URL for REST API.
    #[serde(default = "default_polygon_rest_url")]
    pub rest_base_url: String,
    /// Base URL for WebSocket.
    #[serde(default = "default_polygon_ws_url")]
    pub ws_base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Rate limit (requests per minute).
    #[serde(default = "default_polygon_rate_limit")]
    pub rate_limit_per_minute: u32,
    /// Enable WebSocket streaming.
    #[serde(default = "default_true")]
    pub enable_websocket: bool,
    /// WebSocket reconnect delay in seconds.
    #[serde(default = "default_ws_reconnect_delay")]
    pub ws_reconnect_delay_secs: u64,
    /// Maximum symbols per WebSocket connection.
    #[serde(default = "default_polygon_max_symbols")]
    pub max_symbols_per_connection: usize,
}

fn default_polygon_rest_url() -> String {
    "https://api.polygon.io".to_string()
}

fn default_polygon_ws_url() -> String {
    "wss://socket.polygon.io".to_string()
}

fn default_polygon_rate_limit() -> u32 {
    1000
}

fn default_ws_reconnect_delay() -> u64 {
    5
}

fn default_polygon_max_symbols() -> usize {
    1000
}

impl Default for PolygonConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            rest_base_url: default_polygon_rest_url(),
            ws_base_url: default_polygon_ws_url(),
            timeout_secs: default_timeout(),
            rate_limit_per_minute: default_polygon_rate_limit(),
            enable_websocket: default_true(),
            ws_reconnect_delay_secs: default_ws_reconnect_delay(),
            max_symbols_per_connection: default_polygon_max_symbols(),
        }
    }
}

/// Interactive Brokers configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IbkrConfig {
    /// Host address.
    #[serde(default = "default_ibkr_host")]
    pub host: String,
    /// Port number.
    #[serde(default = "default_ibkr_port")]
    pub port: u16,
    /// Client ID.
    #[serde(default = "default_ibkr_client_id")]
    pub client_id: i32,
    /// Connection timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Read-only mode.
    #[serde(default)]
    pub read_only: bool,
    /// Enable market data subscriptions.
    #[serde(default = "default_true")]
    pub enable_market_data: bool,
    /// Market data type (1=live, 2=frozen, 3=delayed, 4=delayed-frozen).
    #[serde(default = "default_ibkr_market_data_type")]
    pub market_data_type: i32,
}

fn default_ibkr_host() -> String {
    "127.0.0.1".to_string()
}

fn default_ibkr_port() -> u16 {
    7497 // 7496 for live, 7497 for paper
}

fn default_ibkr_client_id() -> i32 {
    1
}

fn default_ibkr_market_data_type() -> i32 {
    1
}

impl Default for IbkrConfig {
    fn default() -> Self {
        Self {
            host: default_ibkr_host(),
            port: default_ibkr_port(),
            client_id: default_ibkr_client_id(),
            timeout_secs: default_timeout(),
            read_only: false,
            enable_market_data: default_true(),
            market_data_type: default_ibkr_market_data_type(),
        }
    }
}

/// Twelve Data configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwelveDataConfig {
    /// API key (required).
    pub api_key: String,
    /// Base URL for REST API.
    #[serde(default = "default_td_rest_url")]
    pub rest_base_url: String,
    /// Base URL for WebSocket.
    #[serde(default = "default_td_ws_url")]
    pub ws_base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Rate limit (requests per minute).
    #[serde(default = "default_td_rate_limit")]
    pub rate_limit_per_minute: u32,
    /// Enable WebSocket streaming.
    #[serde(default = "default_true")]
    pub enable_websocket: bool,
    /// Default timezone.
    #[serde(default = "default_td_timezone")]
    pub timezone: String,
}

fn default_td_rest_url() -> String {
    "https://api.twelvedata.com".to_string()
}

fn default_td_ws_url() -> String {
    "wss://ws.twelvedata.com".to_string()
}

fn default_td_rate_limit() -> u32 {
    800
}

fn default_td_timezone() -> String {
    "UTC".to_string()
}

impl Default for TwelveDataConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            rest_base_url: default_td_rest_url(),
            ws_base_url: default_td_ws_url(),
            timeout_secs: default_timeout(),
            rate_limit_per_minute: default_td_rate_limit(),
            enable_websocket: default_true(),
            timezone: default_td_timezone(),
        }
    }
}

/// Binance configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceConfig {
    /// API key (optional for public data).
    pub api_key: Option<String>,
    /// API secret (optional for signed requests).
    pub api_secret: Option<String>,
    /// Base URL for REST API (spot).
    #[serde(default = "default_binance_spot_url")]
    pub spot_base_url: String,
    /// Base URL for REST API (futures).
    #[serde(default = "default_binance_futures_url")]
    pub futures_base_url: String,
    /// Base URL for WebSocket (spot).
    #[serde(default = "default_binance_spot_ws_url")]
    pub spot_ws_base_url: String,
    /// Base URL for WebSocket (futures).
    #[serde(default = "default_binance_futures_ws_url")]
    pub futures_ws_base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Rate limit (requests per minute, weight-based).
    #[serde(default = "default_binance_rate_limit")]
    pub rate_limit_weight_per_minute: u32,
    /// Enable WebSocket streaming.
    #[serde(default = "default_true")]
    pub enable_websocket: bool,
    /// Use testnet.
    #[serde(default)]
    pub testnet: bool,
    /// Default market type.
    #[serde(default = "default_binance_market_type")]
    pub default_market_type: BinanceMarketType,
}

fn default_binance_spot_url() -> String {
    "https://api.binance.com".to_string()
}

fn default_binance_futures_url() -> String {
    "https://fapi.binance.com".to_string()
}

fn default_binance_spot_ws_url() -> String {
    "wss://stream.binance.com:9443".to_string()
}

fn default_binance_futures_ws_url() -> String {
    "wss://fstream.binance.com".to_string()
}

fn default_binance_rate_limit() -> u32 {
    1200
}

fn default_binance_market_type() -> BinanceMarketType {
    BinanceMarketType::Spot
}

/// Binance market type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinanceMarketType {
    Spot,
    FuturesUsdt,
    FuturesCoin,
    Options,
}

impl Default for BinanceConfig {
    fn default() -> Self {
        Self {
            api_key: None,
            api_secret: None,
            spot_base_url: default_binance_spot_url(),
            futures_base_url: default_binance_futures_url(),
            spot_ws_base_url: default_binance_spot_ws_url(),
            futures_ws_base_url: default_binance_futures_ws_url(),
            timeout_secs: default_timeout(),
            rate_limit_weight_per_minute: default_binance_rate_limit(),
            enable_websocket: default_true(),
            testnet: false,
            default_market_type: default_binance_market_type(),
        }
    }
}

/// Coinbase configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoinbaseConfig {
    /// API key (optional for public data).
    pub api_key: Option<String>,
    /// API secret (optional for signed requests).
    pub api_secret: Option<String>,
    /// API passphrase (optional for signed requests).
    pub api_passphrase: Option<String>,
    /// Base URL for REST API.
    #[serde(default = "default_coinbase_rest_url")]
    pub rest_base_url: String,
    /// Base URL for WebSocket.
    #[serde(default = "default_coinbase_ws_url")]
    pub ws_base_url: String,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    /// Rate limit (requests per second).
    #[serde(default = "default_coinbase_rate_limit")]
    pub rate_limit_per_second: u32,
    /// Enable WebSocket streaming.
    #[serde(default = "default_true")]
    pub enable_websocket: bool,
    /// Use sandbox.
    #[serde(default)]
    pub sandbox: bool,
    /// Product type filter.
    #[serde(default = "default_coinbase_product_type")]
    pub product_type: CoinbaseProductType,
}

fn default_coinbase_rest_url() -> String {
    "https://api.exchange.coinbase.com".to_string()
}

fn default_coinbase_ws_url() -> String {
    "wss://ws-feed.exchange.coinbase.com".to_string()
}

fn default_coinbase_rate_limit() -> u32 {
    10
}

fn default_coinbase_product_type() -> CoinbaseProductType {
    CoinbaseProductType::Spot
}

/// Coinbase product type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoinbaseProductType {
    Spot,
    Futures,
}

impl Default for CoinbaseConfig {
    fn default() -> Self {
        Self {
            api_key: None,
            api_secret: None,
            api_passphrase: None,
            rest_base_url: default_coinbase_rest_url(),
            ws_base_url: default_coinbase_ws_url(),
            timeout_secs: default_timeout(),
            rate_limit_per_second: default_coinbase_rate_limit(),
            enable_websocket: default_true(),
            sandbox: false,
            product_type: default_coinbase_product_type(),
        }
    }
}

/// Mock provider configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockConfig {
    /// Simulated latency in milliseconds.
    #[serde(default = "default_mock_latency")]
    pub latency_ms: u64,
    /// Simulate errors (probability 0.0-1.0).
    #[serde(default)]
    pub error_probability: f64,
    /// Seed for deterministic generation.
    #[serde(default)]
    pub seed: Option<u64>,
    /// Pre-populated data file path.
    pub data_file: Option<String>,
}

fn default_mock_latency() -> u64 {
    10
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            latency_ms: default_mock_latency(),
            error_probability: 0.0,
            seed: Some(42),
            data_file: None,
        }
    }
}

/// Storage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Database URL (PostgreSQL).
    pub database_url: Option<String>,
    /// Redis URL.
    pub redis_url: Option<String>,
    /// Enable caching.
    #[serde(default = "default_true")]
    pub enable_cache: bool,
    /// Cache TTL in seconds.
    #[serde(default = "default_cache_ttl")]
    pub cache_ttl_secs: u64,
    /// Maximum cache size (number of entries).
    #[serde(default = "default_cache_size")]
    pub max_cache_size: usize,
    /// Batch insert size.
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    /// Flush interval in seconds.
    #[serde(default = "default_flush_interval")]
    pub flush_interval_secs: u64,
}

fn default_cache_ttl() -> u64 {
    300
}

fn default_cache_size() -> usize {
    10000
}

fn default_batch_size() -> usize {
    1000
}

fn default_flush_interval() -> u64 {
    60
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            database_url: None,
            redis_url: None,
            enable_cache: default_true(),
            cache_ttl_secs: default_cache_ttl(),
            max_cache_size: default_cache_size(),
            batch_size: default_batch_size(),
            flush_interval_secs: default_flush_interval(),
        }
    }
}

/// Validation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    /// Enable data validation.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Check for gaps in time series.
    #[serde(default = "default_true")]
    pub check_gaps: bool,
    /// Maximum allowed gap (in timeframe units).
    #[serde(default = "default_max_gap")]
    pub max_gap_multiplier: f64,
    /// Check OHLC consistency.
    #[serde(default = "default_true")]
    pub check_ohlc: bool,
    /// Check for outliers (price spikes).
    #[serde(default = "default_true")]
    pub check_outliers: bool,
    /// Outlier threshold (standard deviations).
    #[serde(default = "default_outlier_threshold")]
    pub outlier_threshold: f64,
    /// Minimum volume threshold.
    #[serde(default)]
    pub min_volume: Option<f64>,
    /// Maximum price change per period (ratio).
    #[serde(default = "default_max_price_change")]
    pub max_price_change: f64,
}

fn default_max_gap() -> f64 {
    2.0
}

fn default_outlier_threshold() -> f64 {
    5.0
}

fn default_max_price_change() -> f64 {
    0.5 // 50%
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            enabled: default_true(),
            check_gaps: default_true(),
            max_gap_multiplier: default_max_gap(),
            check_ohlc: default_true(),
            check_outliers: default_true(),
            outlier_threshold: default_outlier_threshold(),
            min_volume: None,
            max_price_change: default_max_price_change(),
        }
    }
}

/// Retry policy configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Maximum retry attempts.
    pub max_retries: u32,
    /// Base delay in milliseconds.
    pub base_delay_ms: u64,
    /// Maximum delay in milliseconds.
    pub max_delay_ms: u64,
    /// Exponential backoff multiplier.
    pub backoff_multiplier: f64,
    /// Jitter factor (0.0-1.0).
    pub jitter: f64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            base_delay_ms: 100,
            max_delay_ms: 10000,
            backoff_multiplier: 2.0,
            jitter: 0.1,
        }
    }
}

impl RetryPolicy {
    /// Calculate delay for a given attempt.
    pub fn delay_for_attempt(&self, attempt: u32) -> Duration {
        let delay = (self.base_delay_ms as f64 * self.backoff_multiplier.powi(attempt as i32))
            .min(self.max_delay_ms as f64);
        let jitter = delay * self.jitter * (rand::random::<f64>() * 2.0 - 1.0);
        Duration::from_millis((delay + jitter).max(0.0) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_data_config() {
        let config = DataConfig::default();
        assert!(config.providers.contains_key("yahoo"));
        assert!(config.providers.contains_key("alpha_vantage"));
        assert!(config.providers.contains_key("polygon"));
        assert!(config.providers.contains_key("ibkr"));
        assert!(config.providers.contains_key("twelve_data"));
        assert!(config.providers.contains_key("binance"));
        assert!(config.providers.contains_key("coinbase"));
        assert!(config.providers.contains_key("mock"));
    }

    #[test]
    fn test_yahoo_config_default() {
        let config = YahooConfig::default();
        assert_eq!(config.base_url, "https://query1.finance.yahoo.com");
        assert_eq!(config.rate_limit_per_minute, 2000);
        assert!(config.auto_adjust);
    }

    #[test]
    fn test_alpha_vantage_config() {
        let config = AlphaVantageConfig::default();
        assert_eq!(config.free_rate_limit_per_minute, 5);
        assert_eq!(config.premium_rate_limit_per_minute, 1200);
        assert!(!config.premium);
    }

    #[test]
    fn test_polygon_config() {
        let config = PolygonConfig::default();
        assert_eq!(config.rate_limit_per_minute, 1000);
        assert!(config.enable_websocket);
    }

    #[test]
    fn test_retry_policy() {
        let policy = RetryPolicy::default();
        let delay1 = policy.delay_for_attempt(0);
        let delay2 = policy.delay_for_attempt(1);
        let delay3 = policy.delay_for_attempt(2);
        // With jitter, delays should be roughly exponential
        assert!(delay2 >= delay1);
        assert!(delay3 >= delay2);
    }

    #[test]
    fn test_binance_market_type() {
        assert_eq!(BinanceMarketType::Spot as u8, 0);
        assert_eq!(BinanceMarketType::FuturesUsdt as u8, 1);
    }
}
