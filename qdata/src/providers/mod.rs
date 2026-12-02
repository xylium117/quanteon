//! Provider infrastructure: trait, registry, and factory.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use dashmap::DashMap;
use futures::Stream;
use serde::{Deserialize, Serialize};
use tracing::{debug, info};

use crate::error::{DataError, Result};
use crate::types::{
    AssetClass, Bar, MarketEvent, OrderBook, Quote, SymbolInfo, TimeRange, Timeframe, Tick,
};

/// Provider capability flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderCapability {
    /// REST API for historical data.
    RestHistorical,
    /// REST API for real-time quotes.
    RestRealtime,
    /// WebSocket for real-time streaming.
    WebSocket,
    /// WebSocket for order book.
    WebSocketOrderBook,
    /// WebSocket for trades.
    WebSocketTrades,
    /// Requires API key.
    RequiresAuth,
    /// Supports fundamental data.
    Fundamentals,
    /// Supports options data.
    Options,
    /// Supports futures data.
    Futures,
    /// Supports crypto data.
    Crypto,
    /// Supports forex data.
    Forex,
    /// Supports equity data.
    Equities,
    /// Supports ETF data.
    Etf,
}

/// Provider health status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderHealth {
    /// Provider is healthy.
    Healthy,
    /// Provider is degraded (some errors but mostly working).
    Degraded,
    /// Provider is unhealthy (consistent errors).
    Unhealthy,
    /// Provider health unknown (not checked yet).
    Unknown,
}

/// Configuration for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider name (e.g., "yahoo", "binance").
    pub name: String,
    /// Whether this provider is enabled.
    pub enabled: bool,
    /// API key (if required).
    pub api_key: Option<String>,
    /// API secret (if required).
    pub api_secret: Option<String>,
    /// Base URL override (optional).
    pub base_url: Option<String>,
    /// Request timeout in seconds.
    pub timeout_seconds: u64,
    /// Maximum retry attempts.
    pub max_retries: u32,
    /// Rate limit: requests per window.
    pub rate_limit: Option<RateLimitConfig>,
    /// Provider-specific options.
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            api_key: None,
            api_secret: None,
            base_url: None,
            timeout_seconds: 30,
            max_retries: 3,
            rate_limit: None,
            extra: HashMap::new(),
        }
    }
}

/// Rate limit configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    /// Maximum requests allowed.
    pub max_requests: u32,
    /// Time window in seconds.
    pub window_seconds: u64,
}

use std::pin::Pin;

/// Stream type aliases for cleaner trait definitions.
/// Using Pin<Box<...>> to support streams that are not Unpin (e.g., from stream::unfold)
pub type BarStream = Pin<Box<dyn Stream<Item = Result<Bar>> + Send>>;
pub type QuoteStream = Pin<Box<dyn Stream<Item = Result<Quote>> + Send>>;
pub type TickStream = Pin<Box<dyn Stream<Item = Result<Tick>> + Send>>;
pub type OrderBookStream = Pin<Box<dyn Stream<Item = Result<OrderBook>> + Send>>;
pub type MarketEventStream = Pin<Box<dyn Stream<Item = Result<MarketEvent>> + Send>>;

/// Core data provider trait.
#[async_trait]
pub trait DataProvider: Send + Sync {
    /// Get the provider name.
    fn name(&self) -> &str;

    /// Get provider capabilities.
    fn capabilities(&self) -> Vec<ProviderCapability>;

    /// Check if provider supports a symbol.
    fn supports_symbol(&self, symbol: &str) -> bool;

    /// Check if provider supports a timeframe.
    fn supports_timeframe(&self, timeframe: Timeframe) -> bool;

    /// Check if provider supports an asset class.
    fn supports_asset_class(&self, asset_class: AssetClass) -> bool;

    /// Get provider health status.
    async fn health_check(&self) -> ProviderHealth {
        ProviderHealth::Unknown
    }

    /// Get historical bars for a symbol.
    async fn get_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Result<Vec<Bar>>;

    /// Get latest quote for a symbol.
    async fn get_quote(&self, symbol: &str) -> Result<Quote>;

    /// Get latest trades for a symbol.
    async fn get_trades(&self, symbol: &str, limit: usize) -> Result<Vec<Tick>>;

    /// Get order book snapshot for a symbol.
    async fn get_order_book(&self, symbol: &str, depth: usize) -> Result<OrderBook>;

    /// Search for symbols matching a query.
    async fn search_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>>;

    /// Get symbol info.
    async fn get_symbol_info(&self, symbol: &str) -> Result<SymbolInfo>;

    /// Subscribe to real-time bars via WebSocket.
    async fn subscribe_bars(
        &self,
        _symbols: Vec<String>,
        _timeframe: Timeframe,
    ) -> Result<BarStream> {
        Err(DataError::unsupported(self.name(), "subscribe_bars"))
    }

    /// Subscribe to real-time quotes via WebSocket.
    async fn subscribe_quotes(
        &self,
        _symbols: Vec<String>,
    ) -> Result<QuoteStream> {
        Err(DataError::unsupported(self.name(), "subscribe_quotes"))
    }

    /// Subscribe to real-time trades via WebSocket.
    async fn subscribe_trades(
        &self,
        _symbols: Vec<String>,
    ) -> Result<TickStream> {
        Err(DataError::unsupported(self.name(), "subscribe_trades"))
    }

    /// Subscribe to order book updates via WebSocket.
    async fn subscribe_order_book(
        &self,
        _symbols: Vec<String>,
        _depth: usize,
    ) -> Result<OrderBookStream> {
        Err(DataError::unsupported(self.name(), "subscribe_order_book"))
    }

    /// Get a unified stream of market events.
    async fn subscribe_events(
        &self,
        _symbols: Vec<String>,
    ) -> Result<MarketEventStream> {
        Err(DataError::unsupported(self.name(), "subscribe_events"))
    }
}

/// Provider registry for managing multiple providers.
pub struct ProviderRegistry {
    providers: DashMap<String, Arc<dyn DataProvider>>,
    default_provider: Option<String>,
}

impl ProviderRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            providers: DashMap::new(),
            default_provider: None,
        }
    }

    /// Register a provider.
    pub fn register(&mut self, provider: Arc<dyn DataProvider>) {
        let name = provider.name().to_string();
        info!("Registering provider: {}", name);
        self.providers.insert(name.clone(), provider);
        if self.default_provider.is_none() {
            self.default_provider = Some(name);
        }
    }

    /// Unregister a provider.
    pub fn unregister(&self, name: &str) -> Option<Arc<dyn DataProvider>> {
        info!("Unregistering provider: {}", name);
        self.providers.remove(name).map(|(_, v)| v)
    }

    /// Get a provider by name.
    pub fn get(&self, name: &str) -> Option<Arc<dyn DataProvider>> {
        self.providers.get(name).map(|v| v.clone())
    }

    /// Get the default provider.
    pub fn get_default(&self) -> Option<Arc<dyn DataProvider>> {
        self.default_provider
            .as_ref()
            .and_then(|name| self.get(name))
    }

    /// Set the default provider.
    pub fn set_default(&mut self, name: &str) -> Result<()> {
        if self.providers.contains_key(name) {
            self.default_provider = Some(name.to_string());
            Ok(())
        } else {
            Err(DataError::provider(name, "Provider not registered"))
        }
    }

    /// List all registered provider names.
    pub fn list(&self) -> Vec<String> {
        self.providers.iter().map(|e| e.key().clone()).collect()
    }

    /// Get all providers that support a symbol.
    pub fn get_for_symbol(&self, symbol: &str) -> Vec<Arc<dyn DataProvider>> {
        self.providers
            .iter()
            .filter(|e| e.value().supports_symbol(symbol))
            .map(|e| e.value().clone())
            .collect()
    }

    /// Get all providers that support a timeframe.
    pub fn get_for_timeframe(&self, timeframe: Timeframe) -> Vec<Arc<dyn DataProvider>> {
        self.providers
            .iter()
            .filter(|e| e.value().supports_timeframe(timeframe))
            .map(|e| e.value().clone())
            .collect()
    }

    /// Get all providers that support an asset class.
    pub fn get_for_asset_class(&self, asset_class: AssetClass) -> Vec<Arc<dyn DataProvider>> {
        self.providers
            .iter()
            .filter(|e| e.value().supports_asset_class(asset_class))
            .map(|e| e.value().clone())
            .collect()
    }

    /// Check health of all providers.
    pub async fn health_check_all(&self) -> HashMap<String, ProviderHealth> {
        let mut results = HashMap::new();
        for entry in self.providers.iter() {
            let name = entry.key().clone();
            let provider = entry.value().clone();
            let health = provider.health_check().await;
            results.insert(name, health);
        }
        results
    }

    /// Get the number of registered providers.
    pub fn len(&self) -> usize {
        self.providers.len()
    }

    /// Check if registry is empty.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Factory for creating providers from configuration.
pub struct ProviderFactory;

impl ProviderFactory {
    /// Create a provider from config.
    #[cfg(feature = "provider-yahoo")]
    pub fn create_yahoo(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::yahoo::YahooProvider;
        Ok(Arc::new(YahooProvider::new(config.clone())?))
    }

    #[cfg(feature = "provider-binance")]
    pub fn create_binance(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::binance::BinanceProvider;
        Ok(Arc::new(BinanceProvider::new(config.clone())?))
    }

    #[cfg(feature = "provider-coinbase")]
    pub fn create_coinbase(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::coinbase::CoinbaseProvider;
        Ok(Arc::new(CoinbaseProvider::new(config.clone())?))
    }

    #[cfg(feature = "provider-alpha_vantage")]
    pub fn create_alpha_vantage(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::alpha_vantage::AlphaVantageProvider;
        Ok(Arc::new(AlphaVantageProvider::new(config.clone())?))
    }

    #[cfg(feature = "provider-polygon")]
    pub fn create_polygon(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::polygon::PolygonProvider;
        Ok(Arc::new(PolygonProvider::new(config.clone())?))
    }

    #[cfg(feature = "provider-twelve_data")]
    pub fn create_twelve_data(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::twelve_data::TwelveDataProvider;
        Ok(Arc::new(TwelveDataProvider::new(config.clone())?))
    }

    #[cfg(feature = "mock")]
    pub fn create_mock(config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        use crate::providers::mock::MockProvider;
        Ok(Arc::new(MockProvider::new(config.clone())?))
    }

    /// Create a provider by name from config.
    pub fn create(name: &str, config: &ProviderConfig) -> Result<Arc<dyn DataProvider>> {
        match name.to_lowercase().as_str() {
            #[cfg(feature = "provider-yahoo")]
            "yahoo" => Self::create_yahoo(config),
            #[cfg(feature = "provider-binance")]
            "binance" => Self::create_binance(config),
            #[cfg(feature = "provider-coinbase")]
            "coinbase" => Self::create_coinbase(config),
            #[cfg(feature = "provider-alpha_vantage")]
            "alpha_vantage" => Self::create_alpha_vantage(config),
            #[cfg(feature = "provider-polygon")]
            "polygon" => Self::create_polygon(config),
            #[cfg(feature = "provider-twelve_data")]
            "twelve_data" => Self::create_twelve_data(config),
            #[cfg(feature = "mock")]
            "mock" => Self::create_mock(config),
            _ => Err(DataError::provider(name, "Unknown provider or feature not enabled")),
        }
    }

    /// Create and register providers from a list of configs.
    pub fn create_and_register(
        configs: &[ProviderConfig],
        registry: &mut ProviderRegistry,
    ) -> Result<()> {
        for config in configs {
            if !config.enabled {
                debug!("Skipping disabled provider: {}", config.name);
                continue;
            }
            let provider = Self::create(&config.name, config)?;
            registry.register(provider);
        }
        Ok(())
    }
}

// Provider implementations
#[cfg(feature = "provider-yahoo")]
pub mod yahoo;
#[cfg(feature = "provider-binance")]
pub mod binance;
#[cfg(feature = "provider-coinbase")]
pub mod coinbase;
#[cfg(feature = "provider-alpha_vantage")]
pub mod alpha_vantage;
#[cfg(feature = "provider-polygon")]
pub mod polygon;
#[cfg(feature = "provider-twelve_data")]
pub mod twelve_data;
#[cfg(feature = "mock")]
pub mod mock;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AssetClass;

    #[test]
    fn test_provider_registry() {
        let registry = ProviderRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_provider_config_default() {
        let config = ProviderConfig::default();
        assert!(config.enabled);
        assert_eq!(config.timeout_seconds, 30);
        assert_eq!(config.max_retries, 3);
    }

    #[test]
    fn test_provider_capabilities() {
        assert_eq!(ProviderCapability::RestHistorical as u32, 0);
        assert_eq!(ProviderCapability::RequiresAuth as u32, 5);
    }

    #[test]
    fn test_asset_class_support() {
        let _ = AssetClass::Equity;
        let _ = AssetClass::Crypto;
        let _ = AssetClass::Forex;
    }
}