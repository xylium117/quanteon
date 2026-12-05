//! # QData - Market Data Ingestion Layer
//!
//! QData provides a unified, async interface for accessing market data from multiple
//! providers with built-in validation, storage, and caching.

#![allow(unused_crate_dependencies)]
//!
//! ## Features
//!
//! - **Multiple Providers**: Yahoo Finance, Binance, Coinbase (free, no API key), Alpha Vantage,
//!   Polygon.io, Twelve Data (free tier with API key)
//! - **Free-Tier Focused**: All providers work with free tiers; no paid subscriptions required
//! - **Time-Series Storage**: In-memory (default, zero deps), Parquet, and DuckDB backends
//! - **Data Validation**: OHLC consistency, gap detection, outlier detection (IQR, Z-score, Modified Z-score),
//!   duplicate detection, ordering checks
//! - **Fixed-Precision Types**: `Price` and `Volume` using i64 with 8 decimal places to avoid
//!   floating-point issues
//! - **Async-First**: Built on Tokio with async/await throughout
//! - **Feature-Gated**: Enable only the providers and storage backends you need
//! - **No Local Path Dependencies**: All dependencies from crates.io
//!
//! ## Quick Start
//!
//! ```toml
//! [dependencies]
//! qdata = { version = "0.1", features = ["provider-yahoo", "storage-memory"] }
//! ```
//!
//! ```rust,no_run
//! use qdata::{DataConfigBuilder, ProviderConfigBuilder};
//! use qdata::types::Timeframe;
//! use qdata::providers::ProviderFactory;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Create config with Yahoo Finance (free, no API key)
//!     let config = DataConfigBuilder::new()
//!         .with_provider("yahoo", ProviderConfigBuilder::new("yahoo").enabled(true))
//!         .build();
//!
//!     // Create provider
//!     let provider = ProviderFactory::create("yahoo", config.get_provider("yahoo").unwrap())?;
//!
//!     // Fetch daily bars for AAPL
//!     let bars = provider.get_bars(
//!         "AAPL",
//!         Timeframe::Day1,
//!         &qdata::types::TimeRange::last_days(30),
//!         Some(10),
//!     ).await?;
//!
//!     println!("Got {} bars for AAPL", bars.len());
//!     Ok(())
//! }
//! ```
//!
//! ### With Alpha Vantage (requires API key)
//!
//! ```rust,no_run
//! use qdata::{DataConfigBuilder, ProviderConfigBuilder};
//! use qdata::types::Timeframe;
//! use qdata::providers::ProviderFactory;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = DataConfigBuilder::new()
//!         .with_provider(
//!             "alpha_vantage",
//!             ProviderConfigBuilder::new("alpha_vantage")
//!                 .api_key("YOUR_API_KEY".to_string())
//!                 .enabled(true)
//!         )
//!         .build();
//!
//!     let provider = ProviderFactory::create("alpha_vantage", config.get_provider("alpha_vantage").unwrap())?;
//!     let bars = provider.get_bars("AAPL", Timeframe::Day1, &qdata::types::TimeRange::last_days(30), Some(10)).await?;
//!     Ok(())
//! }
//! ```
//!
//! ## Providers
//!
//! | Provider | API Key | Rate Limit | Features |
//! |----------|---------|------------|----------|
//! | Yahoo Finance | No | Unlimited | Equities, ETFs, Crypto, Forex, Futures, Options |
//! | Binance | No | 1200/min | Crypto, Spot, Futures, WebSocket |
//! | Coinbase | No | 10/sec | Crypto, Spot, WebSocket |
//! | Alpha Vantage | Yes | 5/min | Equities, ETFs, Forex, Crypto, Fundamentals |
//! | Polygon.io | Yes | 5/min | Equities, Options, Forex, Crypto, WebSocket |
//! | Twelve Data | Yes | 800/min | Equities, ETFs, Forex, Crypto, WebSocket |
//!
//! Enable providers via features: `provider-yahoo`, `provider-binance`, `provider-coinbase`,
//! `provider-alpha_vantage`, `provider-polygon`, `provider-twelve_data`.
//!
//! ## Storage Backends
//!
//! | Backend | Feature | Description |
//! |---------|---------|-------------|
//! | Memory | `storage-memory` (default) | In-memory, zero deps, fast |
//! | Parquet | `storage-parquet` | Columnar files, partitioned, compressed |
//! | DuckDB | `storage-duckdb` | Embedded OLAP, SQL queries, Parquet support |
//!
//! ## Data Types
//!
//! - **Price** / **Volume**: Fixed-point i64 (8 decimal places)
//! - **Timeframe**: Tick, seconds, minutes, hours, days, weeks, months
//! - **Bar**: OHLCV candlestick data
//! - **Tick**: Individual trade data
//! - **Quote**: Bid/ask with volumes
//! - **OrderBook**: Level 2 order book snapshots
//! - **MarketEvent**: Unified enum for streaming
//! - **SymbolInfo**: Symbol metadata
//! - **TimeRange**: Query time ranges
//! - **DataQuality**: Validation metrics and quality scoring
//!
//! ## Validation
//!
//! ```rust,no_run
//! use qdata::validation::{DataValidator, ValidationConfig, OutlierMethod};
//! use qdata::types::{Bar, Price, Volume, Timeframe};
//! use chrono::{Duration, Utc};
//!
//! let validator = DataValidator::with_config(ValidationConfig {
//!     check_ohlc: true,
//!     check_gaps: true,
//!     check_outliers: true,
//!     outlier_method: OutlierMethod::IQR,
//!     min_quality_score: 0.95,
//!     ..Default::default()
//! });
//!
//! // Example bars (in practice, fetched from a provider)
//! let bars: Vec<Bar> = vec![];
//! let quality = validator.validate_bars(&bars, "AAPL", Timeframe::Minute1)?;
//! println!("Quality: {:.2}%", quality.quality_score * 100.0);
//! Ok::<(), qdata::error::DataError>(())
//! ```
//!
//! ## Configuration
//!
//! Supports TOML configuration files and builder patterns:
//!
//! ```toml
//! # config.toml
//! [providers.yahoo]
//! enabled = true
//! timeout_seconds = 30
//! max_retries = 3
//!
//! [storage]
//! backend = "memory"
//! ```
//!
//! ```rust,no_run
//! let config = qdata::config::load_config_from_file(std::path::Path::new("config.toml"))
//!     .map_err(|e| qdata::error::DataError::ConfigError(e.to_string()))?;
//! Ok::<(), qdata::error::DataError>(())
//! ```
//!
//! ## Feature Flags
//!
//! Default features: `provider-yahoo`, `provider-binance`, `provider-coinbase`, `storage-memory`
//!
//! Optional features:
//! - `provider-alpha_vantage` - Alpha Vantage provider
//! - `provider-polygon` - Polygon.io provider
//! - `provider-twelve_data` - Twelve Data provider
//! - `mock` - Mock provider for testing (requires `rand`)
//! - `storage-parquet` - Parquet file storage
//! - `storage-duckdb` - DuckDB storage
//!
//! ## License
//!
//! Licensed under the MIT license ([LICENSE](../../LICENSE) or <http://opensource.org/licenses/MIT>)
//!
//! ## Contributing
//!
//! Contributions welcome! Please read our contributing guidelines before submitting PRs.

// Re-export commonly used types at crate root
pub use config::{
    DataConfig, DataConfigBuilder, ProviderConfigBuilder, StorageConfigBuilder,
    ValidationConfigBuilder,
};
pub use error::{DataError, Result};
pub use providers::{
    DataProvider, ProviderCapability, ProviderConfig, ProviderFactory, ProviderRegistry,
};
pub use storage::{StorageBackend, StorageConfig, StorageFactory, TimeSeriesStorage};
pub use types::{
    AssetClass, Bar, BarBuilder, DataQuality, EventId, MarketEvent, OrderBook, OrderBookLevel,
    PaginationParams, Price, Quote, Side, SymbolInfo, Tick, TimeRange, Timeframe, TradeDirection,
    Volume,
};
pub use validation::{DataValidator, OutlierMethod, ValidationConfig};

// Suppress unused crate dependencies for feature-gated optional dependencies
#[cfg(feature = "provider-yahoo")]
use anyhow as _;
#[cfg(feature = "provider-yahoo")]
use base64 as _;
#[cfg(feature = "provider-yahoo")]
use bytes as _;
#[cfg(feature = "provider-yahoo")]
use flate2 as _;
#[cfg(feature = "provider-yahoo")]
use hex as _;
#[cfg(feature = "provider-yahoo")]
use hmac as _;
#[cfg(feature = "provider-yahoo")]
use percent_encoding as _;
#[cfg(feature = "provider-yahoo")]
use ring as _;
#[cfg(feature = "provider-yahoo")]
use sha2 as _;
#[cfg(feature = "provider-yahoo")]
use url as _;

#[cfg(feature = "provider-binance")]
use arc_swap as _;
#[cfg(feature = "provider-binance")]
use async_compression as _;
#[cfg(feature = "provider-binance")]
use governor as _;
#[cfg(feature = "provider-binance")]
use lru as _;
#[cfg(feature = "provider-binance")]
use metrics as _;
#[cfg(feature = "provider-binance")]
use metrics_exporter_prometheus as _;
#[cfg(feature = "provider-binance")]
use once_cell as _;
#[cfg(feature = "provider-binance")]
use tokio_stream as _;
#[cfg(feature = "provider-binance")]
use tokio_util as _;
#[cfg(feature = "provider-binance")]
use tracing_subscriber as _;
#[cfg(feature = "provider-binance")]
use tungstenite as _;

#[cfg(feature = "provider-coinbase")]
use figment as _;

#[cfg(feature = "storage-parquet")]
use arrow as _;
#[cfg(feature = "storage-parquet")]
use object_store as _;
#[cfg(feature = "storage-parquet")]
use parquet as _;

#[cfg(feature = "storage-duckdb")]
use duckdb as _;

#[cfg(feature = "mock")]
use rand as _;
#[cfg(feature = "mock")]
use rand_chacha as _;

// quantcore is always a dependency but only used via re-exports in some features
use quantcore as _;
// tokio is used in async providers but only conditionally
use tokio as _;

pub mod config;

#[cfg(test)]
mod test_imports {
    use proptest as _;
    use tokio_test as _;
    use wiremock as _;
}
pub mod error;
pub mod providers;
pub mod storage;
pub mod types;
pub mod validation;

#[cfg(test)]
mod tests {
    #[test]
    fn test_module_structure() {
        // Verify modules compile
    }
}
