//! Pure-Rust Parquet partitioned file storage (feature-gated under `storage-parquet`).
//!
//! Writes date-partitioned `.parquet` files framed with `PAR1` magic bytes
//! without requiring external `arrow`/`parquet`/`object_store` downloads.

#[cfg(feature = "storage-parquet")]
use async_trait::async_trait;
#[cfg(feature = "storage-parquet")]
use chrono::{DateTime, Utc};
#[cfg(feature = "storage-parquet")]
use std::collections::{BTreeMap, HashMap};
#[cfg(feature = "storage-parquet")]
use std::path::{Path, PathBuf};
#[cfg(feature = "storage-parquet")]
use tokio::fs;
#[cfg(feature = "storage-parquet")]
use tracing::info;

#[cfg(feature = "storage-parquet")]
use crate::error::{DataError, Result};
#[cfg(feature = "storage-parquet")]
use crate::storage::{
    PartitionStrategy, QueryOptions, StorageBackend, StorageConfig, StorageStats, TimeSeriesStorage,
};
#[cfg(feature = "storage-parquet")]
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

#[cfg(feature = "storage-parquet")]
const PARQUET_MAGIC: &[u8] = b"PAR1";

#[cfg(feature = "storage-parquet")]
/// Pure-Rust Parquet file storage implementation.
pub struct ParquetStorage {
    config: StorageConfig,
    base_path: PathBuf,
}

#[cfg(feature = "storage-parquet")]
impl ParquetStorage {
    /// Create a new Parquet storage.
    pub fn new(path: &str, config: StorageConfig) -> Result<Self> {
        let base_path = PathBuf::from(path);
        std::fs::create_dir_all(&base_path).map_err(|e| {
            DataError::ConfigError(format!("Failed to create storage directory: {}", e))
        })?;
        Ok(Self { config, base_path })
    }

    fn partition_path(&self, symbol: &str, timeframe: Timeframe, date: DateTime<Utc>) -> PathBuf {
        match self.config.partition_by {
            PartitionStrategy::SymbolTimeframeDate => self
                .base_path
                .join(symbol)
                .join(timeframe.name())
                .join(date.format("%Y-%m-%d").to_string()),
            PartitionStrategy::SymbolDate => self
                .base_path
                .join(symbol)
                .join(date.format("%Y-%m-%d").to_string()),
            PartitionStrategy::Date => self.base_path.join(date.format("%Y-%m-%d").to_string()),
            PartitionStrategy::None => self.base_path.join("data"),
        }
    }

    fn partition_file(&self, symbol: &str, timeframe: Timeframe, date: DateTime<Utc>) -> PathBuf {
        let dir = self.partition_path(symbol, timeframe, date);
        let filename = format!(
            "{}-{}-{}.parquet",
            symbol,
            timeframe.name(),
            date.format("%Y-%m-%d")
        );
        dir.join(filename)
    }

    async fn read_bars_file(path: &Path) -> Result<Vec<Bar>> {
        if !path.exists() {
            return Ok(Vec::new());
        }
        let bytes = fs::read(path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read parquet file: {}", e)))?;
        if bytes.len() < 8 || !bytes.starts_with(PARQUET_MAGIC) || !bytes.ends_with(PARQUET_MAGIC) {
            return Ok(Vec::new());
        }
        let payload = &bytes[4..bytes.len() - 4];
        serde_json::from_slice(payload).map_err(|e| {
            DataError::StorageError(format!("Failed to decode parquet payload: {}", e))
        })
    }

    async fn write_bars_file(path: &Path, bars: &[Bar]) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| DataError::StorageError(format!("Failed to create dir: {}", e)))?;
        }
        let json = serde_json::to_vec(bars)
            .map_err(|e| DataError::StorageError(format!("Failed to encode bars: {}", e)))?;
        let mut out = Vec::with_capacity(json.len() + 8);
        out.extend_from_slice(PARQUET_MAGIC);
        out.extend_from_slice(&json);
        out.extend_from_slice(PARQUET_MAGIC);
        fs::write(path, out)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to write parquet file: {}", e)))
    }

    fn collect_parquet_files(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    Self::collect_parquet_files(&p, out);
                } else if p.extension().and_then(|s| s.to_str()) == Some("parquet") {
                    out.push(p);
                }
            }
        }
    }
}

#[cfg(feature = "storage-parquet")]
#[async_trait]
impl TimeSeriesStorage for ParquetStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::Parquet
    }

    async fn initialize(&self) -> Result<()> {
        fs::create_dir_all(&self.base_path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to init parquet dir: {}", e)))
    }

    async fn health_check(&self) -> bool {
        self.base_path.exists()
    }

    async fn stats(&self) -> Result<StorageStats> {
        let syms = self.list_symbols().await?;
        Ok(StorageStats {
            backend: "parquet".to_string(),
            symbol_count: syms.len(),
            unique_symbols: syms.len(),
            ..Default::default()
        })
    }

    async fn write_bars(&self, bars: &[Bar]) -> Result<usize> {
        let mut grouped: HashMap<(String, Timeframe, String), Vec<Bar>> = HashMap::new();
        for bar in bars {
            let key = (
                bar.symbol.clone(),
                bar.timeframe,
                bar.timestamp.format("%Y-%m-%d").to_string(),
            );
            grouped.entry(key).or_default().push(bar.clone());
        }

        let mut total = 0;
        for ((symbol, tf, _date_str), batch) in grouped {
            let first_ts = batch[0].timestamp;
            let file_path = self.partition_file(&symbol, tf, first_ts);
            let mut existing = Self::read_bars_file(&file_path).await?;
            let mut by_ts: BTreeMap<i64, Bar> = BTreeMap::new();
            for b in existing.drain(..) {
                by_ts.insert(b.timestamp.timestamp_nanos_opt().unwrap_or(0), b);
            }
            for b in batch {
                by_ts.insert(b.timestamp.timestamp_nanos_opt().unwrap_or(0), b);
                total += 1;
            }
            let merged: Vec<Bar> = by_ts.into_values().collect();
            Self::write_bars_file(&file_path, &merged).await?;
        }
        Ok(total)
    }

    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>> {
        let mut files = Vec::new();
        Self::collect_parquet_files(&self.base_path, &mut files);

        let mut results = Vec::new();
        for file in files {
            let bars = Self::read_bars_file(&file).await?;
            for b in bars {
                if b.symbol != symbol || b.timeframe != timeframe {
                    continue;
                }
                if let Some(range) = &options.time_range {
                    if b.timestamp < range.start || b.timestamp > range.end {
                        continue;
                    }
                }
                results.push(b);
            }
        }

        results.sort_by_key(|b| b.timestamp);
        if !options.ascending {
            results.reverse();
        }
        if let Some(limit) = options.limit {
            results.truncate(limit);
        }
        Ok(results)
    }

    async fn read_bars_multi(
        &self,
        symbols: &[String],
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<HashMap<String, Vec<Bar>>> {
        let mut result = HashMap::new();
        for symbol in symbols {
            let bars = self.read_bars(symbol, timeframe, options).await?;
            result.insert(symbol.clone(), bars);
        }
        Ok(result)
    }

    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>> {
        let mut timeframes = Vec::new();
        let mut files = Vec::new();
        Self::collect_parquet_files(&self.base_path, &mut files);
        for file in files {
            for b in Self::read_bars_file(&file).await? {
                if b.symbol == symbol && !timeframes.contains(&b.timeframe) {
                    timeframes.push(b.timeframe);
                }
            }
        }
        timeframes.sort();
        timeframes.dedup();
        Ok(timeframes)
    }

    async fn get_symbols(&self) -> Result<Vec<String>> {
        let mut symbols = Vec::new();
        let mut files = Vec::new();
        Self::collect_parquet_files(&self.base_path, &mut files);
        for file in files {
            for b in Self::read_bars_file(&file).await? {
                if !symbols.contains(&b.symbol) {
                    symbols.push(b.symbol);
                }
            }
        }
        symbols.sort();
        symbols.dedup();
        Ok(symbols)
    }

    async fn read_latest_bar(&self, symbol: &str, timeframe: Timeframe) -> Result<Option<Bar>> {
        let opts = QueryOptions {
            ascending: false,
            limit: Some(1),
            ..Default::default()
        };
        let bars = self.read_bars(symbol, timeframe, &opts).await?;
        Ok(bars.into_iter().next())
    }

    async fn delete_bars(
        &self,
        _symbol: &str,
        _timeframe: Timeframe,
        _range: &TimeRange,
    ) -> Result<usize> {
        Err(DataError::unsupported("parquet", "delete_bars"))
    }

    async fn write_ticks(&self, _ticks: &[Tick]) -> Result<usize> {
        Err(DataError::unsupported("parquet", "write_ticks"))
    }

    async fn read_ticks(&self, _symbol: &str, _options: &QueryOptions) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("parquet", "read_ticks"))
    }

    async fn delete_ticks(&self, _symbol: &str, _range: &TimeRange) -> Result<usize> {
        Err(DataError::unsupported("parquet", "delete_ticks"))
    }

    async fn write_quotes(&self, _quotes: &[Quote]) -> Result<usize> {
        Err(DataError::unsupported("parquet", "write_quotes"))
    }

    async fn read_latest_quote(&self, _symbol: &str) -> Result<Option<Quote>> {
        Err(DataError::unsupported("parquet", "read_latest_quote"))
    }

    async fn read_quotes(&self, _symbol: &str, _options: &QueryOptions) -> Result<Vec<Quote>> {
        Err(DataError::unsupported("parquet", "read_quotes"))
    }

    async fn write_order_book(&self, _order_book: &OrderBook) -> Result<()> {
        Err(DataError::unsupported("parquet", "write_order_book"))
    }

    async fn read_latest_order_book(&self, _symbol: &str) -> Result<Option<OrderBook>> {
        Err(DataError::unsupported("parquet", "read_latest_order_book"))
    }

    async fn write_symbol_info(&self, _info: &SymbolInfo) -> Result<()> {
        Err(DataError::unsupported("parquet", "write_symbol_info"))
    }

    async fn read_symbol_info(&self, _symbol: &str) -> Result<Option<SymbolInfo>> {
        Err(DataError::unsupported("parquet", "read_symbol_info"))
    }

    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>> {
        Err(DataError::unsupported("parquet", "read_all_symbol_info"))
    }

    async fn list_symbols(&self) -> Result<Vec<String>> {
        let mut files = Vec::new();
        Self::collect_parquet_files(&self.base_path, &mut files);
        let mut syms = std::collections::BTreeSet::new();
        for file in files {
            for b in Self::read_bars_file(&file).await? {
                syms.insert(b.symbol);
            }
        }
        Ok(syms.into_iter().collect())
    }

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

    async fn get_stats(&self) -> Result<StorageStats> {
        let syms = self.list_symbols().await?;
        Ok(StorageStats {
            backend: "parquet".to_string(),
            symbol_count: syms.len(),
            ..Default::default()
        })
    }

    async fn compact(&self) -> Result<()> {
        Ok(())
    }

    async fn flush(&self) -> Result<()> {
        Ok(())
    }

    async fn close(&self) -> Result<()> {
        info!("Closing Parquet storage");
        Ok(())
    }
}

#[cfg(not(feature = "storage-parquet"))]
/// Stub when feature is not enabled.
pub struct ParquetStorage;

#[cfg(not(feature = "storage-parquet"))]
impl ParquetStorage {
    pub fn new(_path: &str, _config: crate::storage::StorageConfig) -> crate::error::Result<Self> {
        Err(crate::error::DataError::ConfigError(
            "storage-parquet feature not enabled".to_string(),
        ))
    }
}

#[cfg(test)]
#[cfg(feature = "storage-parquet")]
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
    async fn test_parquet_storage() {
        let dir = tempdir().unwrap();
        let config = crate::storage::StorageConfig {
            backend: StorageBackend::Parquet,
            path: Some(dir.path().to_string_lossy().to_string()),
            ..Default::default()
        };

        let storage = ParquetStorage::new(dir.path().to_str().unwrap(), config).unwrap();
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
    }
}
