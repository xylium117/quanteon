//! Configuration types for qdata.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::providers::ProviderConfig;
use crate::storage::{StorageBackend, StorageConfig};
use crate::validation::ValidationConfig;

/// Main configuration for the data ingestion layer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataConfig {
    /// Provider configurations.
    pub providers: HashMap<String, ProviderConfig>,
    /// Storage configuration.
    pub storage: StorageConfig,
    /// Validation configuration.
    pub validation: ValidationConfig,
    /// Default provider to use.
    pub default_provider: Option<String>,
    /// Enable caching.
    pub cache_enabled: bool,
    /// Cache TTL in seconds.
    pub cache_ttl_seconds: u64,
    /// Maximum concurrent requests per provider.
    pub max_concurrent_requests: usize,
    /// Request timeout.
    pub request_timeout: Duration,
}

impl Default for DataConfig {
    fn default() -> Self {
        let mut providers = HashMap::new();

        // Default enabled providers (free, no API key required)
        providers.insert(
            "yahoo".to_string(),
            ProviderConfig {
                name: "yahoo".to_string(),
                enabled: true,
                timeout_seconds: 30,
                max_retries: 3,
                ..Default::default()
            },
        );

        providers.insert(
            "binance".to_string(),
            ProviderConfig {
                name: "binance".to_string(),
                enabled: true,
                timeout_seconds: 30,
                max_retries: 3,
                ..Default::default()
            },
        );

        providers.insert(
            "coinbase".to_string(),
            ProviderConfig {
                name: "coinbase".to_string(),
                enabled: true,
                timeout_seconds: 30,
                max_retries: 3,
                ..Default::default()
            },
        );

        Self {
            providers,
            storage: StorageConfig::default(),
            validation: ValidationConfig::default(),
            default_provider: Some("yahoo".to_string()),
            cache_enabled: true,
            cache_ttl_seconds: 60,
            max_concurrent_requests: 10,
            request_timeout: Duration::from_secs(30),
        }
    }
}

impl DataConfig {
    /// Create a new config with only the specified providers enabled.
    pub fn with_providers(provider_names: &[&str]) -> Self {
        let mut config = Self::default();
        for (name, provider) in config.providers.iter_mut() {
            provider.enabled = provider_names.contains(&name.as_str());
        }
        config
    }

    /// Enable a provider with API key.
    pub fn with_api_key(mut self, provider: &str, api_key: String) -> Self {
        if let Some(p) = self.providers.get_mut(provider) {
            p.api_key = Some(api_key);
            p.enabled = true;
        }
        self
    }

    /// Set storage backend.
    pub fn with_storage(mut self, backend: StorageBackend, path: Option<PathBuf>) -> Self {
        self.storage.backend = backend;
        self.storage.path = path.map(|p| p.to_string_lossy().to_string());
        self
    }

    /// Set validation config.
    pub fn with_validation(mut self, validation: ValidationConfig) -> Self {
        self.validation = validation;
        self
    }

    /// Get enabled provider names.
    pub fn enabled_providers(&self) -> Vec<String> {
        self.providers
            .iter()
            .filter(|(_, p)| p.enabled)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Get a provider config by name.
    pub fn get_provider(&self, name: &str) -> Option<&ProviderConfig> {
        self.providers.get(name)
    }
}

/// Provider-specific configuration builder.
#[derive(Debug, Clone)]
pub struct ProviderConfigBuilder {
    config: ProviderConfig,
}

impl ProviderConfigBuilder {
    /// Create a new builder for a provider.
    pub fn new(name: &str) -> Self {
        Self {
            config: ProviderConfig {
                name: name.to_string(),
                ..Default::default()
            },
        }
    }

    /// Set API key.
    pub fn api_key(mut self, key: String) -> Self {
        self.config.api_key = Some(key);
        self
    }

    /// Set API secret.
    pub fn api_secret(mut self, secret: String) -> Self {
        self.config.api_secret = Some(secret);
        self
    }

    /// Set base URL override.
    pub fn base_url(mut self, url: String) -> Self {
        self.config.base_url = Some(url);
        self
    }

    /// Set timeout.
    pub fn timeout(mut self, seconds: u64) -> Self {
        self.config.timeout_seconds = seconds;
        self
    }

    /// Set max retries.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.config.max_retries = retries;
        self
    }

    /// Set rate limit.
    pub fn rate_limit(mut self, max_requests: u32, window_seconds: u64) -> Self {
        self.config.rate_limit = Some(crate::providers::RateLimitConfig {
            max_requests,
            window_seconds,
        });
        self
    }

    /// Set provider-specific extra option.
    pub fn extra(mut self, key: String, value: serde_json::Value) -> Self {
        self.config.extra.insert(key, value);
        self
    }

    /// Enable/disable provider.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.config.enabled = enabled;
        self
    }

    /// Build the config.
    pub fn build(self) -> ProviderConfig {
        self.config
    }
}

/// Storage configuration builder.
#[derive(Debug, Clone)]
pub struct StorageConfigBuilder {
    config: StorageConfig,
}

impl StorageConfigBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self {
            config: StorageConfig::default(),
        }
    }

    /// Set backend.
    pub fn backend(mut self, backend: StorageBackend) -> Self {
        self.config.backend = backend;
        self
    }

    /// Set storage path.
    pub fn path(mut self, path: PathBuf) -> Self {
        self.config.path = Some(path.to_string_lossy().to_string());
        self
    }

    /// Set partition strategy.
    pub fn partition_by(mut self, strategy: crate::storage::PartitionStrategy) -> Self {
        self.config.partition_by = strategy;
        self
    }

    /// Set compression.
    pub fn compression(mut self, compression: String) -> Self {
        self.config.compression = Some(compression);
        self
    }

    /// Set max rows per partition.
    pub fn max_rows_per_partition(mut self, max_rows: usize) -> Self {
        self.config.max_rows_per_partition = max_rows;
        self
    }

    /// Enable WAL.
    pub fn wal(mut self, enabled: bool) -> Self {
        self.config.wal = enabled;
        self
    }

    /// Build the config.
    pub fn build(self) -> StorageConfig {
        self.config
    }
}

impl Default for StorageConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Validation configuration builder.
#[derive(Debug, Clone)]
pub struct ValidationConfigBuilder {
    config: ValidationConfig,
}

impl ValidationConfigBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self {
            config: ValidationConfig::default(),
        }
    }

    /// Enable/disable OHLC checks.
    pub fn check_ohlc(mut self, enabled: bool) -> Self {
        self.config.check_ohlc = enabled;
        self
    }

    /// Enable/disable gap detection.
    pub fn check_gaps(mut self, enabled: bool) -> Self {
        self.config.check_gaps = enabled;
        self
    }

    /// Enable/disable outlier detection.
    pub fn check_outliers(mut self, enabled: bool) -> Self {
        self.config.check_outliers = enabled;
        self
    }

    /// Enable/disable duplicate detection.
    pub fn check_duplicates(mut self, enabled: bool) -> Self {
        self.config.check_duplicates = enabled;
        self
    }

    /// Enable/disable ordering checks.
    pub fn check_ordering(mut self, enabled: bool) -> Self {
        self.config.check_ordering = enabled;
        self
    }

    /// Set max gap multiplier.
    pub fn max_gap_multiplier(mut self, multiplier: f64) -> Self {
        self.config.max_gap_multiplier = multiplier;
        self
    }

    /// Set outlier detection method.
    pub fn outlier_method(mut self, method: crate::validation::OutlierMethod) -> Self {
        self.config.outlier_method = method;
        self
    }

    /// Set IQR multiplier.
    pub fn iqr_multiplier(mut self, multiplier: f64) -> Self {
        self.config.iqr_multiplier = multiplier;
        self
    }

    /// Set Z-score threshold.
    pub fn zscore_threshold(mut self, threshold: f64) -> Self {
        self.config.zscore_threshold = threshold;
        self
    }

    /// Set minimum quality score.
    pub fn min_quality_score(mut self, score: f64) -> Self {
        self.config.min_quality_score = score;
        self
    }

    /// Build the config.
    pub fn build(self) -> ValidationConfig {
        self.config
    }
}

impl Default for ValidationConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// DataConfig builder.
#[derive(Debug, Clone)]
pub struct DataConfigBuilder {
    config: DataConfig,
}

impl DataConfigBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self {
            config: DataConfig::default(),
        }
    }

    /// Add a provider config.
    pub fn provider(mut self, config: ProviderConfig) -> Self {
        self.config.providers.insert(config.name.clone(), config);
        self
    }

    /// Add a provider using builder.
    pub fn with_provider(mut self, name: &str, builder: ProviderConfigBuilder) -> Self {
        self.config
            .providers
            .insert(name.to_string(), builder.build());
        self
    }

    /// Set storage config.
    pub fn storage(mut self, config: StorageConfig) -> Self {
        self.config.storage = config;
        self
    }

    /// Set storage using builder.
    pub fn with_storage(mut self, builder: StorageConfigBuilder) -> Self {
        self.config.storage = builder.build();
        self
    }

    /// Set validation config.
    pub fn validation(mut self, config: ValidationConfig) -> Self {
        self.config.validation = config;
        self
    }

    /// Set validation using builder.
    pub fn with_validation(mut self, builder: ValidationConfigBuilder) -> Self {
        self.config.validation = builder.build();
        self
    }

    /// Set default provider.
    pub fn default_provider(mut self, name: String) -> Self {
        self.config.default_provider = Some(name);
        self
    }

    /// Enable/disable cache.
    pub fn cache(mut self, enabled: bool) -> Self {
        self.config.cache_enabled = enabled;
        self
    }

    /// Set cache TTL.
    pub fn cache_ttl(mut self, seconds: u64) -> Self {
        self.config.cache_ttl_seconds = seconds;
        self
    }

    /// Set max concurrent requests.
    pub fn max_concurrent(mut self, max: usize) -> Self {
        self.config.max_concurrent_requests = max;
        self
    }

    /// Set request timeout.
    pub fn request_timeout(mut self, timeout: Duration) -> Self {
        self.config.request_timeout = timeout;
        self
    }

    /// Build the config.
    pub fn build(self) -> DataConfig {
        self.config
    }
}

impl Default for DataConfigBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Load config from file (TOML).
pub fn load_config_from_file(path: &PathBuf) -> Result<DataConfig, config::ConfigError> {
    let settings = config::Config::builder()
        .add_source(config::File::from(path.clone()))
        .build()?;

    settings.try_deserialize()
}

/// Save config to file (TOML).
pub fn save_config_to_file(config: &DataConfig, path: &PathBuf) -> Result<(), std::io::Error> {
    let toml = toml::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

    std::fs::write(path, toml)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::ProviderCapability;
    use crate::storage::{PartitionStrategy, StorageBackend};
    use std::time::Duration;

    #[test]
    fn test_default_config() {
        let config = DataConfig::default();
        assert!(config.providers.contains_key("yahoo"));
        assert!(config.providers.contains_key("binance"));
        assert!(config.providers.contains_key("coinbase"));
        assert_eq!(config.storage.backend, StorageBackend::Memory);
    }

    #[test]
    fn test_config_builder() {
        let config = DataConfigBuilder::new()
            .with_provider("yahoo", ProviderConfigBuilder::new("yahoo").enabled(true))
            .with_provider(
                "alpha_vantage",
                ProviderConfigBuilder::new("alpha_vantage")
                    .api_key("test_key".to_string())
                    .enabled(true),
            )
            .with_storage(
                StorageConfigBuilder::new()
                    .backend(StorageBackend::Parquet)
                    .path("/data/parquet".into())
                    .partition_by(PartitionStrategy::SymbolTimeframeDate),
            )
            .with_validation(
                ValidationConfigBuilder::new()
                    .check_ohlc(true)
                    .check_outliers(true)
                    .outlier_method(crate::validation::OutlierMethod::IQR),
            )
            .default_provider("yahoo".to_string())
            .cache(true)
            .cache_ttl(120)
            .max_concurrent(20)
            .request_timeout(Duration::from_secs(60))
            .build();

        assert!(config.providers["yahoo"].enabled);
        assert!(config.providers["alpha_vantage"].enabled);
        assert_eq!(
            config.providers["alpha_vantage"].api_key,
            Some("test_key".to_string())
        );
        assert_eq!(config.storage.backend, StorageBackend::Parquet);
        assert_eq!(
            config.validation.outlier_method,
            crate::validation::OutlierMethod::IQR
        );
    }

    #[test]
    fn test_provider_config_builder() {
        let provider = ProviderConfigBuilder::new("test")
            .api_key("key123".to_string())
            .api_secret("secret456".to_string())
            .timeout(60)
            .max_retries(5)
            .rate_limit(100, 60)
            .extra("custom_option".to_string(), serde_json::json!("value"))
            .build();

        assert_eq!(provider.name, "test");
        assert_eq!(provider.api_key, Some("key123".to_string()));
        assert_eq!(provider.api_secret, Some("secret456".to_string()));
        assert_eq!(provider.timeout_seconds, 60);
        assert_eq!(provider.max_retries, 5);
        assert_eq!(provider.rate_limit.as_ref().unwrap().max_requests, 100);
    }
}
