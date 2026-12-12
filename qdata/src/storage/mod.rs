//! Time-series storage abstraction.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{DataError, Result};
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

/// Storage backend type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackend {
    /// In-memory storage (default).
    Memory,
    /// Parquet file storage.
    Parquet,
    /// DuckDB storage.
    DuckDB,
}

/// Storage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Backend type.
    pub backend: StorageBackend,
    /// Base path for file-based storage.
    pub path: Option<String>,
    /// Partition by (symbol, timeframe, date).
    pub partition_by: PartitionStrategy,
    /// Compression for parquet.
    pub compression: Option<String>,
    /// Maximum rows per file/partition.
    pub max_rows_per_partition: usize,
    /// Enable write-ahead logging.
    pub wal: bool,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            backend: StorageBackend::Memory,
            path: None,
            partition_by: PartitionStrategy::SymbolTimeframeDate,
            compression: Some("zstd".to_string()),
            max_rows_per_partition: 100_000,
            wal: false,
        }
    }
}

/// Partition strategy for file-based storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartitionStrategy {
    /// Partition by symbol, timeframe, and date.
    SymbolTimeframeDate,
    /// Partition by symbol and date only.
    SymbolDate,
    /// Partition by date only.
    Date,
    /// No partitioning (single file).
    None,
}

/// Query options for storage reads.
#[derive(Debug, Clone)]
pub struct QueryOptions {
    /// Time range filter.
    pub time_range: Option<TimeRange>,
    /// Maximum number of results.
    pub limit: Option<usize>,
    /// Offset for pagination.
    pub offset: usize,
    /// Sort order (ascending by default).
    pub ascending: bool,
}

/// Statistics about stored data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageStats {
    /// Storage backend type.
    pub backend: String,
    /// Total number of bars stored.
    pub total_bars: u64,
    /// Total number of ticks stored.
    pub total_ticks: u64,
    /// Total number of quotes stored.
    pub total_quotes: u64,
    /// Number of unique symbols.
    pub unique_symbols: usize,
    /// Number of unique timeframes.
    pub unique_timeframes: usize,
    /// Number of unique symbols (alias).
    pub symbol_count: usize,
    /// Earliest timestamp.
    pub earliest_timestamp: Option<DateTime<Utc>>,
    /// Latest timestamp.
    pub latest_timestamp: Option<DateTime<Utc>>,
    /// Storage size in bytes.
    pub size_bytes: u64,
}

/// Core storage trait for time-series data.
#[async_trait]
pub trait TimeSeriesStorage: Send + Sync {
    /// Get the storage backend type.
    fn backend(&self) -> StorageBackend;

    /// Initialize the storage.
    async fn initialize(&self) -> Result<()>;

    /// Check if storage is healthy.
    async fn health_check(&self) -> bool;

    /// Get storage statistics.
    async fn stats(&self) -> Result<StorageStats>;

    /// Get storage statistics (alias for stats).
    async fn get_stats(&self) -> Result<StorageStats> {
        self.stats().await
    }

    // Bar operations

    /// Write bars (upsert by symbol, timeframe, timestamp).
    async fn write_bars(&self, bars: &[Bar]) -> Result<usize>;

    /// Read bars for a symbol and timeframe.
    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>>;

    /// Read latest bar for a symbol and timeframe.
    async fn read_latest_bar(&self, symbol: &str, timeframe: Timeframe) -> Result<Option<Bar>> {
        let opts = QueryOptions {
            ascending: false,
            limit: Some(1),
            ..Default::default()
        };
        let bars = self.read_bars(symbol, timeframe, &opts).await?;
        Ok(bars.into_iter().next())
    }

    /// Read bars for multiple symbols.
    async fn read_bars_multi(
        &self,
        symbols: &[String],
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<HashMap<String, Vec<Bar>>>;

    /// Delete bars for a symbol/timeframe in a time range.
    async fn delete_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
    ) -> Result<usize>;

    /// Get available timeframes for a symbol.
    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>>;

    /// Get available symbols.
    async fn get_symbols(&self) -> Result<Vec<String>>;

    /// Get available symbols (alias for get_symbols).
    async fn list_symbols(&self) -> Result<Vec<String>> {
        self.get_symbols().await
    }

    /// Get date range for a symbol and timeframe.
    async fn get_date_range(
        &self,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>> {
        let bars = self
            .read_bars(symbol, timeframe, &QueryOptions::default())
            .await?;
        if bars.is_empty() {
            return Ok(None);
        }
        Ok(Some((
            bars.first().unwrap().timestamp,
            bars.last().unwrap().timestamp,
        )))
    }

    // Tick operations

    /// Write ticks.
    async fn write_ticks(&self, ticks: &[Tick]) -> Result<usize>;

    /// Read ticks for a symbol.
    async fn read_ticks(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Tick>>;

    /// Delete ticks for a symbol in a time range.
    async fn delete_ticks(&self, symbol: &str, range: &TimeRange) -> Result<usize>;

    // Quote operations

    /// Write quotes.
    async fn write_quotes(&self, quotes: &[Quote]) -> Result<usize>;

    /// Read latest quote for a symbol.
    async fn read_latest_quote(&self, symbol: &str) -> Result<Option<Quote>>;

    /// Read quotes for a symbol.
    async fn read_quotes(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Quote>>;

    // Order book operations

    /// Write order book snapshot.
    async fn write_order_book(&self, order_book: &OrderBook) -> Result<()>;

    /// Read latest order book for a symbol.
    async fn read_latest_order_book(&self, symbol: &str) -> Result<Option<OrderBook>>;

    // Symbol info operations

    /// Write symbol info.
    async fn write_symbol_info(&self, info: &SymbolInfo) -> Result<()>;

    /// Read symbol info.
    async fn read_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>>;

    /// Read all symbol info.
    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>>;

    // Maintenance

    /// Compact/optimize storage.
    async fn compact(&self) -> Result<()>;

    /// Flush pending writes.
    async fn flush(&self) -> Result<()>;

    /// Close storage.
    async fn close(&self) -> Result<()>;
}

/// Storage factory for creating storage backends.
pub struct StorageFactory;

impl StorageFactory {
    /// Create a storage backend from config.
    pub fn create(config: &StorageConfig) -> Result<Arc<dyn TimeSeriesStorage>> {
        match config.backend {
            StorageBackend::Memory => {
                #[cfg(feature = "storage-memory")]
                {
                    use crate::storage::memory::MemoryStorage;
                    Ok(Arc::new(MemoryStorage::new()))
                }
                #[cfg(not(feature = "storage-memory"))]
                Err(DataError::ConfigError(
                    "storage-memory feature not enabled".to_string(),
                ))
            }
            StorageBackend::Parquet => {
                #[cfg(feature = "storage-parquet")]
                {
                    use crate::storage::parquet::ParquetStorage;
                    let path = config.path.clone().ok_or_else(|| {
                        DataError::ConfigError("Parquet storage requires path".to_string())
                    })?;
                    Ok(Arc::new(ParquetStorage::new(&path, config.clone())?))
                }
                #[cfg(not(feature = "storage-parquet"))]
                Err(DataError::ConfigError(
                    "storage-parquet feature not enabled".to_string(),
                ))
            }
            StorageBackend::DuckDB => {
                #[cfg(feature = "storage-duckdb")]
                {
                    use crate::storage::duckdb::DuckDBStorage;
                    let path = config.path.clone().ok_or_else(|| {
                        DataError::ConfigError("DuckDB storage requires path".to_string())
                    })?;
                    Ok(Arc::new(DuckDBStorage::new(&path, config.clone())?))
                }
                #[cfg(not(feature = "storage-duckdb"))]
                Err(DataError::ConfigError(
                    "storage-duckdb feature not enabled".to_string(),
                ))
            }
        }
    }
}

/// Default query options.
impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            time_range: None,
            limit: None,
            offset: 0,
            ascending: true,
        }
    }
}

impl QueryOptions {
    /// Create query options with time range.
    pub fn with_time_range(range: TimeRange) -> Self {
        Self {
            time_range: Some(range),
            ..Default::default()
        }
    }

    /// Set limit.
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Set offset.
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = offset;
        self
    }

    /// Set sort order.
    pub fn with_order(mut self, ascending: bool) -> Self {
        self.ascending = ascending;
        self
    }
}

// Storage implementations
#[cfg(feature = "storage-duckdb")]
pub mod duckdb;
#[cfg(feature = "storage-memory")]
pub mod memory;
#[cfg(feature = "storage-parquet")]
pub mod parquet;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_config_default() {
        let config = StorageConfig::default();
        assert_eq!(config.backend, StorageBackend::Memory);
        assert_eq!(config.partition_by, PartitionStrategy::SymbolTimeframeDate);
    }

    #[test]
    fn test_query_options() {
        let opts = QueryOptions::default()
            .with_limit(100)
            .with_offset(50)
            .with_order(false);

        assert_eq!(opts.limit, Some(100));
        assert_eq!(opts.offset, 50);
        assert!(!opts.ascending);
    }
}
