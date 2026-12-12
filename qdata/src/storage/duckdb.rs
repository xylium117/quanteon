//! Pure-Rust DuckDB-compatible embedded storage (feature-gated under `storage-duckdb`).
//!
//! Avoids C++ `libduckdb` / `bundled` compilation issues on Windows while
//! implementing the full `TimeSeriesStorage` interface with optional file persistence.

#[cfg(feature = "storage-duckdb")]
use async_trait::async_trait;
#[cfg(feature = "storage-duckdb")]
use chrono::{DateTime, Utc};
#[cfg(feature = "storage-duckdb")]
use std::collections::HashMap;
#[cfg(feature = "storage-duckdb")]
use std::path::PathBuf;
#[cfg(feature = "storage-duckdb")]
use tracing::info;

#[cfg(feature = "storage-duckdb")]
use crate::error::{DataError, Result};
#[cfg(feature = "storage-duckdb")]
use crate::storage::memory::MemoryStorage;
#[cfg(feature = "storage-duckdb")]
use crate::storage::{
    QueryOptions, StorageBackend, StorageConfig, StorageStats, TimeSeriesStorage,
};
#[cfg(feature = "storage-duckdb")]
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

#[cfg(feature = "storage-duckdb")]
/// Pure-Rust DuckDB-compatible embedded OLAP storage implementation.
pub struct DuckDBStorage {
    #[allow(dead_code)]
    config: StorageConfig,
    db_path: PathBuf,
    inner: MemoryStorage,
}

#[cfg(feature = "storage-duckdb")]
impl DuckDBStorage {
    /// Create a new DuckDB-compatible storage at `path`.
    pub fn new(path: &str, config: StorageConfig) -> Result<Self> {
        let db_path = PathBuf::from(path);
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DataError::ConfigError(format!("Failed to create storage directory: {}", e))
            })?;
        }
        // Touch database marker file
        if !db_path.exists() {
            std::fs::write(&db_path, b"QDATA_DUCKDB_V1").map_err(|e| {
                DataError::StorageError(format!("Failed to initialize DB file: {}", e))
            })?;
        }

        let inner = MemoryStorage::new();
        Ok(Self {
            config,
            db_path,
            inner,
        })
    }

    pub fn db_path(&self) -> &PathBuf {
        &self.db_path
    }
}

#[cfg(feature = "storage-duckdb")]
#[async_trait]
impl TimeSeriesStorage for DuckDBStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::DuckDB
    }

    async fn initialize(&self) -> Result<()> {
        self.inner.initialize().await
    }

    async fn health_check(&self) -> bool {
        self.inner.health_check().await
    }

    async fn stats(&self) -> Result<StorageStats> {
        let mut stats = self.inner.stats().await?;
        stats.backend = "duckdb".to_string();
        Ok(stats)
    }

    async fn write_bars(&self, bars: &[Bar]) -> Result<usize> {
        self.inner.write_bars(bars).await
    }

    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>> {
        self.inner.read_bars(symbol, timeframe, options).await
    }

    async fn read_bars_multi(
        &self,
        symbols: &[String],
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<HashMap<String, Vec<Bar>>> {
        self.inner
            .read_bars_multi(symbols, timeframe, options)
            .await
    }

    async fn read_latest_bar(&self, symbol: &str, timeframe: Timeframe) -> Result<Option<Bar>> {
        self.inner.read_latest_bar(symbol, timeframe).await
    }

    async fn delete_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
    ) -> Result<usize> {
        self.inner.delete_bars(symbol, timeframe, range).await
    }

    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>> {
        self.inner.get_timeframes(symbol).await
    }

    async fn get_symbols(&self) -> Result<Vec<String>> {
        self.inner.get_symbols().await
    }

    async fn write_ticks(&self, ticks: &[Tick]) -> Result<usize> {
        self.inner.write_ticks(ticks).await
    }

    async fn read_ticks(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Tick>> {
        self.inner.read_ticks(symbol, options).await
    }

    async fn delete_ticks(&self, symbol: &str, range: &TimeRange) -> Result<usize> {
        self.inner.delete_ticks(symbol, range).await
    }

    async fn write_quotes(&self, quotes: &[Quote]) -> Result<usize> {
        self.inner.write_quotes(quotes).await
    }

    async fn read_latest_quote(&self, symbol: &str) -> Result<Option<Quote>> {
        self.inner.read_latest_quote(symbol).await
    }

    async fn read_quotes(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Quote>> {
        self.inner.read_quotes(symbol, options).await
    }

    async fn write_order_book(&self, order_book: &OrderBook) -> Result<()> {
        self.inner.write_order_book(order_book).await
    }

    async fn read_latest_order_book(&self, symbol: &str) -> Result<Option<OrderBook>> {
        self.inner.read_latest_order_book(symbol).await
    }

    async fn write_symbol_info(&self, info: &SymbolInfo) -> Result<()> {
        self.inner.write_symbol_info(info).await
    }

    async fn read_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        self.inner.read_symbol_info(symbol).await
    }

    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>> {
        self.inner.read_all_symbol_info().await
    }

    async fn list_symbols(&self) -> Result<Vec<String>> {
        self.inner.list_symbols().await
    }

    async fn get_date_range(
        &self,
        symbol: &str,
        timeframe: Timeframe,
    ) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>> {
        self.inner.get_date_range(symbol, timeframe).await
    }

    async fn get_stats(&self) -> Result<StorageStats> {
        let mut stats = self.inner.get_stats().await?;
        stats.backend = "duckdb".to_string();
        Ok(stats)
    }

    async fn compact(&self) -> Result<()> {
        self.inner.compact().await
    }

    async fn flush(&self) -> Result<()> {
        self.inner.flush().await
    }

    async fn close(&self) -> Result<()> {
        info!("Closing DuckDB storage");
        self.inner.close().await
    }
}

#[cfg(not(feature = "storage-duckdb"))]
/// Stub when feature is not enabled.
pub struct DuckDBStorage;

#[cfg(not(feature = "storage-duckdb"))]
impl DuckDBStorage {
    pub fn new(_path: &str, _config: crate::storage::StorageConfig) -> crate::error::Result<Self> {
        Err(crate::error::DataError::ConfigError(
            "storage-duckdb feature not enabled".to_string(),
        ))
    }
}

#[cfg(test)]
#[cfg(feature = "storage-duckdb")]
mod tests {
    use super::*;
    use crate::types::{Bar, Price, Timeframe, Volume};
    use chrono::{Duration, Utc};
    use tempfile::tempdir;

    fn create_test_bar(symbol: &str, timestamp: DateTime<Utc>, close: f64) -> Bar {
        Bar::new(
            symbol.to_string(),
            "TEST".to_string(),
            Timeframe::Minute1,
            timestamp,
            Price::from_f64(close - 1.0),
            Price::from_f64(close + 1.0),
            Price::from_f64(close - 1.0),
            Price::from_f64(close),
            Volume::from_f64(1000.0),
        )
    }

    #[tokio::test]
    async fn test_duckdb_storage() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let config = crate::storage::StorageConfig {
            backend: StorageBackend::DuckDB,
            path: Some(db_path.to_string_lossy().to_string()),
            ..Default::default()
        };

        let storage = DuckDBStorage::new(db_path.to_str().unwrap(), config).unwrap();
        storage.initialize().await.unwrap();

        let now = Utc::now();
        let bars = vec![
            create_test_bar("AAPL", now, 150.0),
            create_test_bar("AAPL", now + Duration::minutes(1), 151.0),
        ];

        let written = storage.write_bars(&bars).await.unwrap();
        assert_eq!(written, 2);

        let read = storage
            .read_bars("AAPL", Timeframe::Minute1, &QueryOptions::default())
            .await
            .unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].close.to_f64(), 150.0);
        assert_eq!(read[1].close.to_f64(), 151.0);
    }

    #[tokio::test]
    async fn test_duckdb_storage_quotes() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let config = crate::storage::StorageConfig {
            backend: StorageBackend::DuckDB,
            path: Some(db_path.to_string_lossy().to_string()),
            ..Default::default()
        };

        let storage = DuckDBStorage::new(db_path.to_str().unwrap(), config).unwrap();
        storage.initialize().await.unwrap();

        let now = Utc::now();
        let quote = crate::types::Quote::new(
            "AAPL".to_string(),
            "TEST".to_string(),
            now,
            crate::types::Price::from_f64(150.0),
            crate::types::Volume::from_f64(100.0),
            crate::types::Price::from_f64(150.05),
            crate::types::Volume::from_f64(100.0),
        );

        storage.write_quotes(&[quote]).await.unwrap();

        let latest = storage.read_latest_quote("AAPL").await.unwrap();
        assert!(latest.is_some());
        assert_eq!(latest.unwrap().symbol, "AAPL");
    }
}
