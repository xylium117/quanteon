//! Data provider trait, registry, and factory.

pub mod alpha_vantage;
pub mod binance;
pub mod coinbase;
pub mod ibkr;
pub mod mock;
pub mod polygon;
pub mod twelve_data;
pub mod yahoo;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures::Stream;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::config::{ProviderConfig, RetryPolicy};
use crate::error::{DataError, Result};
use crate::types::{
    Bar, EventId, MarketEvent, PaginationParams, SymbolInfo, Timeframe, TimeRange, Tick, Quote, OrderBook,
};
use crate::validation::DataValidator;

/// Trait for market data providers.
#[async_trait]
pub trait DataProvider: Send + Sync {
    /// Get the provider name.
    fn name(&self) -> &'static str;

    /// Get the provider display name.
    fn display_name(&self) -> &'static str {
        self.name()
    }

    /// Check if the provider is available/connected.
    async fn is_available(&self) -> bool {
        true
    }

    /// Connect to the provider.
    async fn connect(&mut self) -> Result<()>;

    /// Disconnect from the provider.
    async fn disconnect(&mut self) -> Result<()>;

    /// Get supported timeframes.
    fn supported_timeframes(&self) -> Vec<Timeframe>;

    /// Get supported asset classes.
    fn supported_asset_classes(&self) -> Vec<crate::types::AssetClass>;

    /// Search for symbols.
    async fn search_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolInfo>>;

    /// Get symbol information.
    async fn get_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>>;

    /// Get historical bars.
    async fn get_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Bar>>;

    /// Get latest bars (most recent N bars).
    async fn get_latest_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        limit: usize,
    ) -> Result<Vec<Bar>>;

    /// Get historical ticks.
    async fn get_ticks(
        &self,
        symbol: &str,
        range: TimeRange,
        pagination: Option<PaginationParams>,
    ) -> Result<Vec<Tick>>;

    /// Get latest quote.
    async fn get_quote(&self, symbol: &str) -> Result<Quote>;

    /// Get order book snapshot.
    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook>;

    /// Subscribe to real-time bars.
    async fn subscribe_bars(
        &self,
        symbols: Vec<String>,
        timeframe: Timeframe,
    ) -> Result<mpsc::Receiver<MarketEvent>>;

    /// Subscribe to real-time ticks.
    async fn subscribe_ticks(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>>;

    /// Subscribe to real-time quotes.
    async fn subscribe_quotes(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>>;

    /// Subscribe to order book updates.
    async fn subscribe_order_book(&self, symbols: Vec<String>) -> Result<mpsc::Receiver<MarketEvent>>;

    /// Unsubscribe from all streams.
    async fn unsubscribe_all(&self) -> Result<()>;

    /// Get rate limit info.
    fn rate_limit(&self) -> RateLimitInfo;

    /// Get provider health status.
    async fn health_check(&self) -> ProviderHealth;

    /// Validate a symbol for this provider.
    fn validate_symbol(&self, symbol: &str) -> Result<()>;

    /// Validate a timeframe for this provider.
    fn validate_timeframe(&self, timeframe: Timeframe) -> Result<()> {
        crate::validation::validate_timeframe(self.name(), timeframe)
    }
}

/// Rate limit information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitInfo {
    /// Provider name.
    pub provider: String,
    /// Maximum requests per window.
    pub max_requests: u32,
    /// Window duration.
    pub window: Duration,
    /// Remaining requests in current window.
    pub remaining: u32,
    /// Reset time (Unix timestamp).
    pub reset_at: Option<u64>,
}

impl RateLimitInfo {
    /// Create new rate limit info.
    pub fn new(provider: String, max_requests: u32, window: Duration) -> Self {
        Self {
            provider,
            max_requests,
            window,
            remaining: max_requests,
            reset_at: None,
        }
    }

    /// Check if rate limited.
    pub fn is_limited(&self) -> bool {
        self.remaining == 0
    }
}

/// Provider health status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderHealth {
    /// Provider name.
    pub provider: String,
    /// Whether the provider is healthy.
    pub healthy: bool,
    /// Status message.
    pub message: String,
    /// Last check timestamp.
    pub last_check: DateTime<Utc>,
    /// Latency in milliseconds.
    pub latency_ms: Option<u64>,
    /// Error rate (0.0 - 1.0).
    pub error_rate: f64,
}

impl ProviderHealth {
    /// Create a healthy status.
    pub fn healthy(provider: String, message: String, latency_ms: Option<u64>) -> Self {
        Self {
            provider,
            healthy: true,
            message,
            last_check: Utc::now(),
            latency_ms,
            error_rate: 0.0,
        }
    }

    /// Create an unhealthy status.
    pub fn unhealthy(provider: String, message: String) -> Self {
        Self {
            provider,
            healthy: false,
            message,
            last_check: Utc::now(),
            latency_ms: None,
            error_rate: 1.0,
        }
    }
}

/// Provider capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCapabilities {
    /// Provider name.
    pub name: String,
    /// Supports historical bars.
    pub historical_bars: bool,
    /// Supports historical ticks.
    pub historical_ticks: bool,
    /// Supports real-time bars.
    pub realtime_bars: bool,
    /// Supports real-time ticks.
    pub realtime_ticks: bool,
    /// Supports quotes.
    pub quotes: bool,
    /// Supports order book.
    pub order_book: bool,
    /// Supports WebSocket streaming.
    pub websocket: bool,
    /// Supports fundamental data.
    pub fundamentals: bool,
    /// Supports options data.
    pub options: bool,
    /// Supports crypto.
    pub crypto: bool,
    /// Supports forex.
    pub forex: bool,
    /// Supports futures.
    pub futures: bool,
    /// Requires API key.
    pub requires_api_key: bool,
    /// Free tier available.
    pub free_tier: bool,
}

/// Base provider implementation with common functionality.
pub struct BaseProvider {
    name: &'static str,
    display_name: &'static str,
    config: ProviderConfig,
    validator: DataValidator,
    retry_policy: RetryPolicy,
    connected: bool,
    rate_limiter: Arc<dyn RateLimiter>,
    health: Arc<parking_lot::RwLock<ProviderHealth>>,
}

impl BaseProvider {
    /// Create a new base provider.
    pub fn new(
        name: &'static str,
        display_name: &'static str,
        config: ProviderConfig,
        validator: DataValidator,
        retry_policy: RetryPolicy,
        rate_limiter: Arc<dyn RateLimiter>,
    ) -> Self {
        let health = ProviderHealth::healthy(
            name.to_string(),
            "Initialized".to_string(),
            None,
        );

        Self {
            name,
            display_name,
            config,
            validator,
            retry_policy,
            connected: false,
            rate_limiter,
            health: Arc::new(parking_lot::RwLock::new(health)),
        }
    }

    /// Get the provider name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Get the display name.
    pub fn display_name(&self) -> &'static str {
        self.display_name
    }

    /// Get the config.
    pub fn config(&self) -> &ProviderConfig {
        &self.config
    }

    /// Get the validator.
    pub fn validator(&self) -> &DataValidator {
        &self.validator
    }

    /// Get the retry policy.
    pub fn retry_policy(&self) -> RetryPolicy {
        self.retry_policy
    }

    /// Check if connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Set connected state.
    pub fn set_connected(&mut self, connected: bool) {
        self.connected = connected;
    }

    /// Get rate limiter.
    pub fn rate_limiter(&self) -> Arc<dyn RateLimiter> {
        self.rate_limiter.clone()
    }

    /// Update health status.
    pub fn update_health(&self, health: ProviderHealth) {
        *self.health.write() = health;
    }

    /// Get health status.
    pub fn health(&self) -> ProviderHealth {
        self.health.read().clone()
    }

    /// Execute with retry logic.
    pub async fn with_retry<F, Fut, T>(&self, mut f: F) -> Result<T>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let mut last_error = None;

        for attempt in 0..=self.retry_policy.max_retries {
            // Check rate limit
            if let Err(e) = self.rate_limiter.acquire().await {
                warn!("Rate limit exceeded for {}: {}", self.name, e);
                if attempt < self.retry_policy.max_retries {
                    let delay = self.retry_policy.delay_for_attempt(attempt);
                    tokio::time::sleep(delay).await;
                    continue;
                } else {
                    return Err(e);
                }
            }

            match f().await {
                Ok(result) => {
                    // Reset error rate on success
                    self.update_health(ProviderHealth::healthy(
                        self.name.to_string(),
                        "OK".to_string(),
                        None,
                    ));
                    return Ok(result);
                }
                Err(e) => {
                    last_error = Some(e.clone());

                    // Update health with error
                    let mut health = self.health.read().clone();
                    health.error_rate = (health.error_rate * 0.9) + 0.1;
                    if health.error_rate > 0.5 {
                        health.healthy = false;
                    }
                    self.update_health(health);

                    // Check if error is retryable
                    if !e.is_retryable() || attempt >= self.retry_policy.max_retries {
                        return Err(e);
                    }

                    let delay = self.retry_policy.delay_for_attempt(attempt);
                    debug!(
                        "Retry {}/{} for {} after {:?}: {}",
                        attempt + 1,
                        self.retry_policy.max_retries,
                        self.name,
                        delay,
                        e
                    );
                    tokio::time::sleep(delay).await;
                }
            }
        }

        Err(last_error.unwrap_or_else(|| DataError::retry_exhausted(
            self.name,
            self.retry_policy.max_retries,
            "Unknown error",
        )))
    }
}

/// Rate limiter trait.
#[async_trait]
pub trait RateLimiter: Send + Sync {
    /// Acquire a permit.
    async fn acquire(&self) -> Result<()>;

    /// Try to acquire a permit without blocking.
    fn try_acquire(&self) -> Result<()>;

    /// Get current rate limit info.
    fn info(&self) -> RateLimitInfo;

    /// Reset the rate limiter.
    fn reset(&self);
}

/// Simple token bucket rate limiter.
pub struct TokenBucketRateLimiter {
    info: Arc<parking_lot::RwLock<RateLimitInfo>>,
    tokens: Arc<parking_lot::Mutex<f64>>,
    refill_rate: f64, // tokens per second
}

impl TokenBucketRateLimiter {
    /// Create a new token bucket rate limiter.
    pub fn new(max_requests: u32, window: Duration) -> Self {
        let refill_rate = max_requests as f64 / window.as_secs_f64();
        let info = RateLimitInfo::new(String::new(), max_requests, window);

        Self {
            info: Arc::new(parking_lot::RwLock::new(info)),
            tokens: Arc::new(parking_lot::Mutex::new(max_requests as f64)),
            refill_rate,
        }
    }

    /// Create with provider name.
    pub fn with_provider(provider: String, max_requests: u32, window: Duration) -> Self {
        let mut limiter = Self::new(max_requests, window);
        limiter.info.write().provider = provider;
        limiter
    }
}

#[async_trait]
impl RateLimiter for TokenBucketRateLimiter {
    async fn acquire(&self) -> Result<()> {
        self.try_acquire()
    }

    fn try_acquire(&self) -> Result<()> {
        let mut tokens = self.tokens.lock();
        let mut info = self.info.write();

        // Refill tokens based on elapsed time
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();

        if let Some(last_refill) = info.reset_at {
            let elapsed = now - last_refill as f64;
            *tokens = (*tokens + elapsed * self.refill_rate).min(info.max_requests as f64);
        }

        info.reset_at = Some(now as u64);

        if *tokens >= 1.0 {
            *tokens -= 1.0;
            info.remaining = *tokens as u32;
            Ok(())
        } else {
            info.remaining = 0;
            Err(DataError::rate_limit(
                &info.provider,
                info.max_requests,
                format!("{:?}", info.window),
            ))
        }
    }

    fn info(&self) -> RateLimitInfo {
        self.info.read().clone()
    }

    fn reset(&self) {
        let mut tokens = self.tokens.lock();
        let mut info = self.info.write();
        *tokens = info.max_requests as f64;
        info.remaining = info.max_requests;
    }
}

/// Provider registry for managing multiple providers.
pub struct ProviderRegistry {
    providers: DashMap<String, Arc<dyn DataProvider>>,
    default_provider: Arc<parking_lot::RwLock<Option<String>>>,
}

impl ProviderRegistry {
    /// Create a new provider registry.
    pub fn new() -> Self {
        Self {
            providers: DashMap::new(),
            default_provider: Arc::new(parking_lot::RwLock::new(None)),
        }
    }

    /// Register a provider.
    pub fn register(&self, provider: Arc<dyn DataProvider>) {
        let name = provider.name().to_string();
        info!("Registering provider: {}", name);
        self.providers.insert(name.clone(), provider);
    }

    /// Unregister a provider.
    pub fn unregister(&self, name: &str) -> bool {
        self.providers.remove(name).is_some()
    }

    /// Get a provider by name.
    pub fn get(&self, name: &str) -> Option<Arc<dyn DataProvider>> {
        self.providers.get(name).map(|p| p.clone())
    }

    /// Get the default provider.
    pub fn get_default(&self) -> Option<Arc<dyn DataProvider>> {
        let default = self.default_provider.read().clone();
        default.and_then(|name| self.get(&name))
    }

    /// Set the default provider.
    pub fn set_default(&self, name: &str) -> Result<()> {
        if self.providers.contains_key(name) {
            *self.default_provider.write() = Some(name.to_string());
            Ok(())
        } else {
            Err(DataError::provider("registry", format!("Provider '{}' not found", name)))
        }
    }

    /// List all registered providers.
    pub fn list(&self) -> Vec<String> {
        self.providers.iter().map(|p| p.key().clone()).collect()
    }

    /// Get provider count.
    pub fn count(&self) -> usize {
        self.providers.len()
    }

    /// Check if a provider is registered.
    pub fn contains(&self, name: &str) -> bool {
        self.providers.contains_key(name)
    }

    /// Get provider capabilities.
    pub fn capabilities(&self, name: &str) -> Option<ProviderCapabilities> {
        self.get(name).map(|p| ProviderCapabilities {
            name: p.name().to_string(),
            historical_bars: true, // Would be determined by provider
            historical_ticks: true,
            realtime_bars: true,
            realtime_ticks: true,
            quotes: true,
            order_book: true,
            websocket: true,
            fundamentals: false,
            options: false,
            crypto: true,
            forex: true,
            futures: true,
            requires_api_key: false,
            free_tier: true,
        })
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Provider factory for creating providers from configuration.
pub struct ProviderFactory;

impl ProviderFactory {
    /// Create a provider from configuration.
    pub fn create(config: &ProviderConfig, validator: DataValidator, retry_policy: RetryPolicy) -> Result<Arc<dyn DataProvider>> {
        match config {
            ProviderConfig::Yahoo(cfg) => {
                let provider = yahoo::YahooProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::AlphaVantage(cfg) => {
                let provider = alpha_vantage::AlphaVantageProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::Polygon(cfg) => {
                let provider = polygon::PolygonProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::Ibkr(cfg) => {
                let provider = ibkr::IbkrProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::TwelveData(cfg) => {
                let provider = twelve_data::TwelveDataProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::Binance(cfg) => {
                let provider = binance::BinanceProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::Coinbase(cfg) => {
                let provider = coinbase::CoinbaseProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
            ProviderConfig::Mock(cfg) => {
                let provider = mock::MockProvider::new(cfg.clone(), validator, retry_policy)?;
                Ok(Arc::new(provider))
            }
        }
    }

    /// Create all providers from a DataConfig.
    pub fn create_all(
        config: &crate::config::DataConfig,
    ) -> Result<ProviderRegistry> {
        let registry = ProviderRegistry::new();

        for (name, provider_config) in &config.providers {
            let validator = DataValidator::new(config.validation.clone());
            let retry_policy = RetryPolicy {
                max_retries: config.max_retries,
                base_delay_ms: config.retry_base_delay_ms,
                max_delay_ms: config.retry_max_delay_ms,
                backoff_multiplier: 2.0,
                jitter: 0.1,
            };

            let provider = Self::create(provider_config, validator, retry_policy)?;
            registry.register(provider);
        }

        if let Some(default) = &config.default_provider {
            registry.set_default(default)?;
        }

        Ok(registry)
    }
}

/// Stream adapter for converting provider streams.
pub struct StreamAdapter<T> {
    receiver: mpsc::Receiver<T>,
}

impl<T> StreamAdapter<T> {
    /// Create a new stream adapter.
    pub fn new(receiver: mpsc::Receiver<T>) -> Self {
        Self { receiver }
    }
}

impl<T> Stream for StreamAdapter<T>
where
    T: std::fmt::Debug + Send + 'static,
{
    type Item = T;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        self.receiver.poll_recv(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ProviderConfig, RetryPolicy};
    use crate::validation::DataValidator;

    #[test]
    fn test_provider_registry() {
        let registry = ProviderRegistry::new();
        assert_eq!(registry.count(), 0);

        // Can't easily test with real providers without async, but we can test the registry structure
    }

    #[test]
    fn test_rate_limit_info() {
        let info = RateLimitInfo::new("test".to_string(), 100, Duration::from_secs(60));
        assert_eq!(info.max_requests, 100);
        assert_eq!(info.remaining, 100);
        assert!(!info.is_limited());
    }

    #[test]
    fn test_provider_health() {
        let health = ProviderHealth::healthy("test".to_string(), "OK".to_string(), Some(50));
        assert!(health.healthy);
        assert_eq!(health.latency_ms, Some(50));

        let health = ProviderHealth::unhealthy("test".to_string(), "Connection failed".to_string());
        assert!(!health.healthy);
        assert_eq!(health.error_rate, 1.0);
    }

    #[test]
    fn test_token_bucket_rate_limiter() {
        let limiter = TokenBucketRateLimiter::with_provider("test".to_string(), 10, Duration::from_secs(60));

        // Should allow 10 requests
        for _ in 0..10 {
            assert!(limiter.try_acquire().is_ok());
        }

        // 11th should fail
        assert!(limiter.try_acquire().is_err());

        let info = limiter.info();
        assert_eq!(info.remaining, 0);
    }

    #[test]
    fn test_retry_policy() {
        let policy = RetryPolicy::default();
        assert_eq!(policy.max_retries, 3);
        assert_eq!(policy.base_delay_ms, 100);
    }
}