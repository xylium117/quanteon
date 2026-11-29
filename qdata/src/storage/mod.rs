//! Time-series storage layer with support for multiple backends.
//!
//! Provides a unified interface for storing and querying market data across
//! TimescaleDB, InfluxDB IOx/3.x, QuestDB, DuckDB, and Parquet files.

pub mod cache;
pub mod duckdb;
pub mod influxdb;
pub mod parquet;
pub mod questdb;
pub mod timescaledb;

use crate::error::{DataError, Result};
use crate::types::{Bar, Tick, TimeRange, Timeframe};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// Storage backend type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackend {
    /// TimescaleDB (PostgreSQL extension for time-series).
    TimescaleDB,
    /// InfluxDB IOx/3.x (columnar time-series database).
    InfluxDB,
    /// QuestDB (SQL-based time-series database).
    QuestDB,
    /// DuckDB (embedded OLAP database).
    DuckDB,
    /// Partitioned Parquet files (columnar storage).
    Parquet,
    /// Redis/Memcached cache layer.
    Cache,
}

/// Storage configuration for a specific backend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "backend", content = "config")]
pub enum StorageConfig {
    /// TimescaleDB configuration.
    TimescaleDB(TimescaleDBConfig),
    /// InfluxDB configuration.
    InfluxDB(InfluxDBConfig),
    /// QuestDB configuration.
    QuestDB(QuestDBConfig),
    /// DuckDB configuration.
    DuckDB(DuckDBConfig),
    /// Parquet configuration.
    Parquet(ParquetConfig),
    /// Cache configuration.
    Cache(CacheConfig),
}

/// TimescaleDB-specific configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimescaleDBConfig {
    /// Database connection URL.
    pub database_url: String,
    /// Maximum connection pool size.
    #[serde(default = "default_pool_size")]
    pub max_pool_size: u32,
    /// Minimum connection pool size.
    #[serde(default = "default_min_pool_size")]
    pub min_pool_size: u32,
    /// Connection timeout in seconds.
    #[serde(default = "default_connect_timeout")]
    pub connect_timeout_secs: u64,
    /// Enable continuous aggregates.
    #[serde(default = "default_true")]
    pub enable_continuous_aggregates: bool,
    /// Enable compression.
    #[serde(default = "default_true")]
    pub enable_compression: bool,
    /// Compression chunk interval (e.g., "7 days").
    #[serde(default = "default_compression_chunk")]
    pub compression_chunk_interval: String,
    /// Data retention period (e.g., "5 years").
    #[serde(default = "default_retention")]
    pub retention_period: String,
    /// Chunk time interval for hypertables.
    #[serde(default = "default_chunk_interval")]
    pub chunk_time_interval: String,
}

fn default_pool_size() -> u32 { 20 }
fn default_min_pool_size() -> u32 { 5 }
fn default_connect_timeout() -> u64 { 30 }
fn default_true() -> bool { true }
fn default_compression_chunk() -> String { "7 days".to_string() }
fn default_retention() -> String { "5 years".to_string() }
fn default_chunk_interval() -> String { "1 day".to_string() }

impl Default for TimescaleDBConfig {
    fn default() -> Self {
        Self {
            database_url: String::new(),
            max_pool_size: default_pool_size(),
            min_pool_size: default_min_pool_size(),
            connect_timeout_secs: default_connect_timeout(),
            enable_continuous_aggregates: default_true(),
            enable_compression: default_true(),
            compression_chunk_interval: default_compression_chunk(),
            retention_period: default_retention(),
            chunk_time_interval: default_chunk_interval(),
        }
    }
}

/// InfluxDB IOx/3.x configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfluxDBConfig {
    /// InfluxDB host URL.
    pub host: String,
    /// API token.
    pub token: String,
    /// Organization name.
    pub org: String,
    /// Default bucket.
    pub bucket: String,
    /// Request timeout in seconds.
    #[serde(default = "default_influx_timeout")]
    pub timeout_secs: u64,
    /// Batch size for writes.
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    /// Flush interval in milliseconds.
    #[serde(default = "default_flush_interval")]
    pub flush_interval_ms: u64,
    /// Precision for timestamps.
    #[serde(default = "default_precision")]
    pub precision: String,
    /// Enable GZIP compression.
    #[serde(default = "default_true")]
    pub gzip: bool,
}

fn default_influx_timeout() -> u64 { 30 }
fn default_batch_size() -> usize { 5000 }
fn default_flush_interval() -> u64 { 1000 }
fn default_precision() -> String { "ns".to_string() }

impl Default for InfluxDBConfig {
    fn default() -> Self {
        Self {
            host: "http://localhost:8086".to_string(),
            token: String::new(),
            org: String::new(),
            bucket: "market_data".to_string(),
            timeout_secs: default_influx_timeout(),
            batch_size: default_batch_size(),
            flush_interval_ms: default_flush_interval(),
            precision: default_precision(),
            gzip: default_true(),
        }
    }
}

/// QuestDB configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestDBConfig {
    /// QuestDB host URL (HTTP).
    pub http_host: String,
    /// QuestDB ILP host (for line protocol).
    pub ilp_host: String,
    /// ILP port.
    #[serde(default = "default_ilp_port")]
    pub ilp_port: u16,
    /// Username for authentication.
    pub username: Option<String>,
    /// Password for authentication.
    pub password: Option<String>,
    /// Request timeout in seconds.
    #[serde(default = "default_influx_timeout")]
    pub timeout_secs: u64,
    /// Batch size for ILP writes.
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    /// Table partitioning (by DAY, MONTH, YEAR).
    #[serde(default = "default_partition")]
    pub partition_by: String,
    /// Enable WAL (Write-Ahead Log).
    #[serde(default = "default_true")]
    pub enable_wal: bool,
}

fn default_ilp_port() -> u16 { 9009 }
fn default_partition() -> String { "DAY".to_string() }

impl Default for QuestDBConfig {
    fn default() -> Self {
        Self {
            http_host: "http://localhost:9000".to_string(),
            ilp_host: "localhost".to_string(),
            ilp_port: default_ilp_port(),
            username: None,
            password: None,
            timeout_secs: default_influx_timeout(),
            batch_size: default_batch_size(),
            partition_by: default_partition(),
            enable_wal: default_true(),
        }
    }
}

/// DuckDB configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuckDBConfig {
    /// Database file path (or :memory: for in-memory).
    pub path: String,
    /// Enable parallel query execution.
    #[serde(default = "default_true")]
    pub parallel: bool,
    /// Memory limit for queries (e.g., "4GB").
    #[serde(default = "default_memory_limit")]
    pub memory_limit: String,
    /// Thread count for parallel execution.
    #[serde(default = "default_thread_count")]
    pub threads: usize,
    /// Enable HTTPFS for S3/Parquet access.
    #[serde(default = "default_true")]
    pub enable_httpfs: bool,
    /// Read-only mode.
    #[serde(default)]
    pub read_only: bool,
}

fn default_memory_limit() -> String { "4GB".to_string() }
fn default_thread_count() -> usize { 4 }

impl Default for DuckDBConfig {
    fn default() -> Self {
        Self {
            path: ":memory:".to_string(),
            parallel: default_true(),
            memory_limit: default_memory_limit(),
            threads: default_thread_count(),
            enable_httpfs: default_true(),
            read_only: false,
        }
    }
}

/// Parquet storage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParquetConfig {
    /// Root directory for partitioned files.
    pub root_path: String,
    /// Partition by (symbol, year, month).
    #[serde(default = "default_partition_by")]
    pub partition_by: Vec<String>,
    /// Compression codec.
    #[serde(default = "default_compression")]
    pub compression: String,
    /// Row group size.
    #[serde(default = "default_row_group_size")]
    pub row_group_size: usize,
    /// Page size.
    #[serde(default = "default_page_size")]
    pub page_size: usize,
    /// Enable dictionary encoding.
    #[serde(default = "default_true")]
    pub dictionary_encoding: bool,
    /// Enable statistics for predicate pushdown.
    #[serde(default = "default_true")]
    pub statistics: bool,
    /// Bloom filter columns.
    #[serde(default)]
    pub bloom_filter_columns: Vec<String>,
    /// File version.
    #[serde(default = "default_parquet_version")]
    pub version: String,
    /// Object store configuration (for S3/GCS/Azure).
    pub object_store: Option<ObjectStoreConfig>,
}

fn default_partition_by() -> Vec<String> { vec!["symbol".to_string(), "year".to_string(), "month".to_string()] }
fn default_compression() -> String { "zstd".to_string() }
fn default_row_group_size() -> usize { 128 * 1024 }
fn default_page_size() -> usize { 1024 * 1024 }
fn default_parquet_version() -> String { "2.0".to_string() }

impl Default for ParquetConfig {
    fn default() -> Self {
        Self {
            root_path: "./data/parquet".to_string(),
            partition_by: default_partition_by(),
            compression: default_compression(),
            row_group_size: default_row_group_size(),
            page_size: default_page_size(),
            dictionary_encoding: default_true(),
            statistics: default_true(),
            bloom_filter_columns: vec!["symbol".to_string()],
            version: default_parquet_version(),
            object_store: None,
        }
    }
}

/// Object store configuration for cloud storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "config")]
pub enum ObjectStoreConfig {
    /// Local filesystem.
    Local(LocalConfig),
    /// AWS S3.
    S3(S3Config),
    /// Azure Blob Storage.
    Azure(AzureConfig),
    /// Google Cloud Storage.
    GCS(GCSConfig),
    /// HTTP/HTTPS.
    Http(HttpConfig),
    /// In-memory (for testing).
    Memory(MemoryConfig),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalConfig {
    pub root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
    pub endpoint: Option<String>,
    #[serde(default)]
    pub allow_http: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureConfig {
    pub account: String,
    pub container: String,
    pub access_key: Option<String>,
    pub sas_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GCSConfig {
    pub bucket: String,
    pub service_account_path: Option<String>,
    pub application_credentials: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpConfig {
    pub base_url: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {}

/// Cache configuration (Redis/Memcached).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Redis connection URL.
    pub redis_url: String,
    /// Default TTL in seconds.
    #[serde(default = "default_cache_ttl")]
    pub default_ttl_secs: u64,
    /// Maximum cache size (entries).
    #[serde(default = "default_cache_size")]
    pub max_entries: usize,
    /// Connection pool size.
    #[serde(default = "default_pool_size")]
    pub pool_size: u32,
    /// Enable compression for cached values.
    #[serde(default = "default_true")]
    pub compress: bool,
    /// Cache key prefix.
    #[serde(default = "default_key_prefix")]
    pub key_prefix: String,
    /// TTL policies per timeframe.
    #[serde(default)]
    pub ttl_policies: HashMap<Timeframe, u64>,
}

fn default_cache_ttl() -> u64 { 300 }
fn default_cache_size() -> usize { 10000 }
fn default_key_prefix() -> String { "quanteon:cache:".to_string() }

impl Default for CacheConfig {
    fn default() -> Self {
        let mut ttl_policies = HashMap::new();
        ttl_policies.insert(Timeframe::Tick, 60);
        ttl_policies.insert(Timeframe::Second1, 60);
        ttl_policies.insert(Timeframe::Minute1, 300);
        ttl_policies.insert(Timeframe::Minute5, 300);
        ttl_policies.insert(Timeframe::Minute15, 600);
        ttl_policies.insert(Timeframe::Hour1, 1800);
        ttl_policies.insert(Timeframe::Day1, 86400);
        ttl_policies.insert(Timeframe::Week1, 604800);
        ttl_policies.insert(Timeframe::Month1, 2592000);

        Self {
            redis_url: "redis://localhost:6379".to_string(),
            default_ttl_secs: default_cache_ttl(),
            max_entries: default_cache_size(),
            pool_size: default_pool_size(),
            compress: default_true(),
            key_prefix: default_key_prefix(),
            ttl_policies,
        }
    }
}

/// Unified storage trait for time-series data.
#[async_trait]
pub trait TimeSeriesStorage: Send + Sync {
    /// Get the storage backend type.
    fn backend(&self) -> StorageBackend;

    /// Initialize the storage (create tables, indexes, etc.).
    async fn initialize(&self) -> Result<()>;

    /// Check if storage is healthy/connected.
    async fn health_check(&self) -> Result<bool>;

    /// Close connections and cleanup.
    async fn close(&self) -> Result<()>;

    // Bar (OHLCV) operations
    /// Insert bars (batched).
    async fn insert_bars(&self, bars: &[Bar]) -> Result<u64>;

    /// Query bars for a symbol and time range.
    async fn query_bars(
        &self,
        symbol: &str,
        exchange: Option<&str>,
        timeframe: Timeframe,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Result<Vec<Bar>>;

    /// Get the latest bar for a symbol.
    async fn get_latest_bar(&self, symbol: &str, exchange: Option<&str>, timeframe: Timeframe) -> Result<Option<Bar>>;

    /// Count bars in a time range.
    async fn count_bars(&self, symbol: &str, timeframe: Timeframe, range: &TimeRange) -> Result<u64>;

    /// Delete bars for a symbol/timeframe.
    async fn delete_bars(&self, symbol: &str, timeframe: Timeframe, range: &TimeRange) -> Result<u64>;

    // Tick operations
    /// Insert ticks (batched).
    async fn insert_ticks(&self, ticks: &[Tick]) -> Result<u64>;

    /// Query ticks for a symbol and time range.
    async fn query_ticks(
        &self,
        symbol: &str,
        exchange: Option<&str>,
        range: &TimeRange,
        limit: Option<usize>,
    ) -> Result<Vec<Tick>>;

    /// Get the latest tick for a symbol.
    async fn get_latest_tick(&self, symbol: &str, exchange: Option<&str>) -> Result<Option<Tick>>;

    /// Count ticks in a time range.
    async fn count_ticks(&self, symbol: &str, range: &TimeRange) -> Result<u64>;

    /// Delete ticks for a symbol.
    async fn delete_ticks(&self, symbol: &str, range: &TimeRange) -> Result<u64>;

    // Metadata operations
    /// Get available symbols.
    async fn list_symbols(&self, exchange: Option<&str>) -> Result<Vec<String>>;

    /// Get available timeframes for a symbol.
    async fn list_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>>;

    /// Get data quality metrics.
    async fn get_data_quality(&self, symbol: &str, timeframe: Timeframe, range: &TimeRange) -> Result<crate::types::DataQuality>;

    /// Get storage statistics.
    async fn get_stats(&self) -> Result<StorageStats>;
}

/// Storage statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    /// Total bars stored.
    pub total_bars: u64,
    /// Total ticks stored.
    pub total_ticks: u64,
    /// Storage size in bytes.
    pub storage_size_bytes: u64,
    /// Number of unique symbols.
    pub symbol_count: usize,
    /// Oldest data timestamp.
    pub oldest_timestamp: Option<chrono::DateTime<chrono::Utc>>,
    /// Newest data timestamp.
    pub newest_timestamp: Option<chrono::DateTime<chrono::Utc>>,
    /// Backend-specific metrics.
    pub backend_metrics: HashMap<String, serde_json::Value>,
}

/// Factory for creating storage backends.
pub struct StorageFactory;

impl StorageFactory {
    /// Create a storage backend from configuration.
    pub async fn create(config: StorageConfig) -> Result<Arc<dyn TimeSeriesStorage>> {
        match config {
            StorageConfig::TimescaleDB(cfg) => {
                let storage = timescaledb::TimescaleDBStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
            StorageConfig::InfluxDB(cfg) => {
                let storage = influxdb::InfluxDBStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
            StorageConfig::QuestDB(cfg) => {
                let storage = questdb::QuestDBStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
            StorageConfig::DuckDB(cfg) => {
                let storage = duckdb::DuckDBStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
            StorageConfig::Parquet(cfg) => {
                let storage = parquet::ParquetStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
            StorageConfig::Cache(cfg) => {
                let storage = cache::CacheStorage::new(cfg).await?;
                Ok(Arc::new(storage))
            }
        }
    }

    /// Create multiple storage backends for tiered storage.
    pub async fn create_tiered(configs: Vec<StorageConfig>) -> Result<Vec<Arc<dyn TimeSeriesStorage>>> {
        let mut storages = Vec::new();
        for config in configs {
            storages.push(Self::create(config).await?);
        }
        Ok(storages)
    }
}

/// Multi-backend storage that routes to appropriate backend.
pub struct MultiStorage {
    /// Primary storage (for writes and recent reads).
    pub primary: Arc<dyn TimeSeriesStorage>,
    /// Secondary storages (for historical reads, analytics).
    pub secondaries: Vec<Arc<dyn TimeSeriesStorage>>,
    /// Cache layer.
    pub cache: Option<Arc<dyn TimeSeriesStorage>>,
}

impl MultiStorage {
    /// Create a new multi-storage instance.
    pub fn new(
        primary: Arc<dyn TimeSeriesStorage>,
        secondaries: Vec<Arc<dyn TimeSeriesStorage>>,
        cache: Option<Arc<dyn TimeSeriesStorage>>,
    ) -> Self {
        Self { primary, secondaries, cache }
    }

    /// Get the primary storage.
    pub fn primary(&self) -> &Arc<dyn TimeSeriesStorage> {
        &self.primary
    }

    /// Get secondary storages.
    pub fn secondaries(&self) -> &[Arc<dyn TimeSeriesStorage>] {
        &self.secondaries
    }

    /// Get cache storage.
    pub fn cache(&self) -> Option<&Arc<dyn TimeSeriesStorage>> {
        self.cache.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_config_serialization() {
        let config = StorageConfig::TimescaleDB(TimescaleDBConfig::default());
        let serialized = serde_json::to_string(&config).unwrap();
        assert!(serialized.contains("TimescaleDB"));

        let deserialized: StorageConfig = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized, config);
    }

    #[test]
    fn test_timescale_config_defaults() {
        let cfg = TimescaleDBConfig::default();
        assert_eq!(cfg.max_pool_size, 20);
        assert_eq!(cfg.chunk_time_interval, "1 day");
        assert!(cfg.enable_continuous_aggregates);
        assert!(cfg.enable_compression);
    }

    #[test]
    fn test_parquet_config_defaults() {
        let cfg = ParquetConfig::default();
        assert_eq!(cfg.partition_by, vec!["symbol", "year", "month"]);
        assert_eq!(cfg.compression, "zstd");
        assert!(cfg.dictionary_encoding);
        assert!(cfg.statistics);
    }

    #[test]
    fn test_cache_config_ttl_policies() {
        let cfg = CacheConfig::default();
        assert!(cfg.ttl_policies.contains_key(&Timeframe::Minute1));
        assert!(cfg.ttl_policies.contains_key(&Timeframe::Day1));
        assert_eq!(cfg.ttl_policies[&Timeframe::Minute1], 300);
        assert_eq!(cfg.ttl_policies[&Timeframe::Day1], 86400);
    }
}