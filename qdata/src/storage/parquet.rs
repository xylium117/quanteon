//! Parquet file storage (feature-gated).

#[cfg(feature = "storage-parquet")]
use std::collections::HashMap;
#[cfg(feature = "storage-parquet")]
use std::path::{Path, PathBuf};
#[cfg(feature = "storage-parquet")]
use std::sync::Arc;

#[cfg(feature = "storage-parquet")]
use arrow::array::{Int64Array, StringArray, TimestampNanosecondArray, UInt64Array};
#[cfg(feature = "storage-parquet")]
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
#[cfg(feature = "storage-parquet")]
use arrow::record_batch::RecordBatch;
#[cfg(feature = "storage-parquet")]
use async_trait::async_trait;
#[cfg(feature = "storage-parquet")]
use chrono::{DateTime, Utc};
#[cfg(feature = "storage-parquet")]
use object_store::{local::LocalFileSystem, ObjectStore};
#[cfg(feature = "storage-parquet")]
use parquet::arrow::ArrowWriter;
#[cfg(feature = "storage-parquet")]
use parquet::basic::Compression;
#[cfg(feature = "storage-parquet")]
use parquet::file::properties::WriterProperties;
#[cfg(feature = "storage-parquet")]
use tokio::fs;
#[cfg(feature = "storage-parquet")]
use tracing::{debug, info, warn};

#[cfg(feature = "storage-parquet")]
use crate::error::{DataError, Result};
#[cfg(feature = "storage-parquet")]
use crate::storage::{
    QueryOptions, StorageBackend, StorageConfig, StorageStats, TimeSeriesStorage,
};
#[cfg(feature = "storage-parquet")]
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

#[cfg(feature = "storage-parquet")]
/// Parquet file storage implementation.
pub struct ParquetStorage {
    config: StorageConfig,
    base_path: PathBuf,
    store: Arc<dyn ObjectStore>,
    schema: Arc<Schema>,
}

#[cfg(feature = "storage-parquet")]
impl ParquetStorage {
    /// Create a new Parquet storage.
    pub fn new(path: &str, config: StorageConfig) -> Result<Self> {
        let base_path = PathBuf::from(path);
        let store = Arc::new(LocalFileSystem::new_with_prefix(&base_path).map_err(|e| {
            DataError::ConfigError(format!("Failed to create local file system: {}", e))
        })?);

        // Create bar schema
        let schema = Arc::new(Schema::new(vec![
            Field::new("symbol", DataType::Utf8, false),
            Field::new("exchange", DataType::Utf8, false),
            Field::new("timeframe", DataType::Utf8, false),
            Field::new(
                "timestamp",
                DataType::Timestamp(TimeUnit::Nanosecond, None),
                false,
            ),
            Field::new("open", DataType::Int64, false),
            Field::new("high", DataType::Int64, false),
            Field::new("low", DataType::Int64, false),
            Field::new("close", DataType::Int64, false),
            Field::new("volume", DataType::Int64, false),
            Field::new("trade_count", DataType::UInt64, true),
            Field::new("vwap", DataType::Int64, true),
            Field::new("bid_volume", DataType::Int64, true),
            Field::new("ask_volume", DataType::Int64, true),
        ]));

        // Ensure base directory exists
        std::fs::create_dir_all(&base_path).map_err(|e| {
            DataError::ConfigError(format!("Failed to create storage directory: {}", e))
        })?;

        Ok(Self {
            config,
            base_path,
            store,
            schema,
        })
    }

    /// Get the partition path for a symbol/timeframe/date.
    fn partition_path(&self, symbol: &str, timeframe: Timeframe, date: DateTime<Utc>) -> PathBuf {
        match self.config.partition_by {
            crate::storage::PartitionStrategy::SymbolTimeframeDate => self
                .base_path
                .join(symbol)
                .join(timeframe.name())
                .join(date.format("%Y-%m-%d").to_string()),
            crate::storage::PartitionStrategy::SymbolDate => self
                .base_path
                .join(symbol)
                .join(date.format("%Y-%m-%d").to_string()),
            crate::storage::PartitionStrategy::Date => {
                self.base_path.join(date.format("%Y-%m-%d").to_string())
            }
            crate::storage::PartitionStrategy::None => self.base_path.join("data"),
        }
    }

    /// Get the file path for a partition.
    fn partition_file(&self, symbol: &str, timeframe: Timeframe, date: DateTime<Utc>) -> PathBuf {
        let dir = self.partition_path(symbol, timeframe, date);
        let filename = format!(
            "{}-{}-{}.parquet",
            symbol,
            timeframe.name(),
            date.format("%Y%m%d")
        );
        dir.join(filename)
    }

    /// Convert bars to record batch.
    fn bars_to_batch(&self, bars: &[Bar]) -> Result<RecordBatch> {
        let _len = bars.len();

        let symbols = StringArray::from(bars.iter().map(|b| b.symbol.as_str()).collect::<Vec<_>>());
        let exchanges =
            StringArray::from(bars.iter().map(|b| b.exchange.as_str()).collect::<Vec<_>>());
        let timeframes =
            StringArray::from(bars.iter().map(|b| b.timeframe.name()).collect::<Vec<_>>());
        let timestamps = TimestampNanosecondArray::from(
            bars.iter()
                .map(|b| b.timestamp.timestamp_nanos_opt().unwrap_or(0))
                .collect::<Vec<_>>(),
        );
        let opens = Int64Array::from(bars.iter().map(|b| b.open.raw()).collect::<Vec<_>>());
        let highs = Int64Array::from(bars.iter().map(|b| b.high.raw()).collect::<Vec<_>>());
        let lows = Int64Array::from(bars.iter().map(|b| b.low.raw()).collect::<Vec<_>>());
        let closes = Int64Array::from(bars.iter().map(|b| b.close.raw()).collect::<Vec<_>>());
        let volumes = Int64Array::from(bars.iter().map(|b| b.volume.raw()).collect::<Vec<_>>());

        let trade_counts: Vec<Option<u64>> = bars.iter().map(|b| b.trade_count).collect();
        let trade_count_array = UInt64Array::from(trade_counts);

        let vwaps: Vec<Option<i64>> = bars.iter().map(|b| b.vwap.map(|p| p.raw())).collect();
        let vwap_array = Int64Array::from(vwaps);

        let bid_volumes: Vec<Option<i64>> =
            bars.iter().map(|b| b.bid_volume.map(|v| v.raw())).collect();
        let bid_volume_array = Int64Array::from(bid_volumes);

        let ask_volumes: Vec<Option<i64>> =
            bars.iter().map(|b| b.ask_volume.map(|v| v.raw())).collect();
        let ask_volume_array = Int64Array::from(ask_volumes);

        RecordBatch::try_new(
            self.schema.clone(),
            vec![
                Arc::new(symbols),
                Arc::new(exchanges),
                Arc::new(timeframes),
                Arc::new(timestamps),
                Arc::new(opens),
                Arc::new(highs),
                Arc::new(lows),
                Arc::new(closes),
                Arc::new(volumes),
                Arc::new(trade_count_array),
                Arc::new(vwap_array),
                Arc::new(bid_volume_array),
                Arc::new(ask_volume_array),
            ],
        )
        .map_err(|e| DataError::StorageError(format!("Failed to create record batch: {}", e)))
    }

    /// Write a record batch to a parquet file.
    async fn write_batch(&self, path: &Path, batch: RecordBatch) -> Result<()> {
        // Create parent directory
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await.map_err(|e| {
                DataError::StorageError(format!("Failed to create directory: {}", e))
            })?;
        }

        let file = fs::File::create(path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to create file: {}", e)))?;

        let compression = match self.config.compression.as_deref() {
            Some("zstd") => Compression::ZSTD(parquet::basic::ZstdLevel::default()),
            Some("snappy") => Compression::SNAPPY,
            Some("lz4") => Compression::LZ4,
            Some("gzip") => Compression::GZIP(parquet::basic::GzipLevel::default()),
            _ => Compression::UNCOMPRESSED,
        };

        let props = WriterProperties::builder()
            .set_compression(compression)
            .set_max_row_group_bytes(Some(self.config.max_rows_per_partition as usize))
            .build();

        // Convert tokio file to std file for ArrowWriter (needs std::io::Write)
        let std_file = tokio::fs::File::into_std(file).await;
        let mut writer = ArrowWriter::try_new(std_file, self.schema.clone(), Some(props))
            .map_err(|e| DataError::StorageError(format!("Failed to create writer: {}", e)))?;

        writer
            .write(&batch)
            .map_err(|e| DataError::StorageError(format!("Failed to write batch: {}", e)))?;

        writer
            .close()
            .map_err(|e| DataError::StorageError(format!("Failed to close writer: {}", e)))?;

        Ok(())
    }

    /// Read bars from a parquet file.
    async fn read_partition(&self, path: &Path, range: Option<&TimeRange>) -> Result<Vec<Bar>> {
        if !path.exists() {
            return Ok(Vec::new());
        }

        let file = std::fs::File::open(path)
            .map_err(|e| DataError::StorageError(format!("Failed to open file: {}", e)))?;

        let reader = parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file)
            .map_err(|e| DataError::StorageError(format!("Failed to create reader: {}", e)))?
            .build()
            .map_err(|e| DataError::StorageError(format!("Failed to build reader: {}", e)))?;

        let mut bars = Vec::new();

        for batch in reader {
            let batch = batch
                .map_err(|e| DataError::StorageError(format!("Failed to read batch: {}", e)))?;

            let symbols = batch
                .column(0)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap();
            let exchanges = batch
                .column(1)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap();
            let timeframes = batch
                .column(2)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap();
            let timestamps = batch
                .column(3)
                .as_any()
                .downcast_ref::<TimestampNanosecondArray>()
                .unwrap();
            let opens = batch
                .column(4)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let highs = batch
                .column(5)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let lows = batch
                .column(6)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let closes = batch
                .column(7)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let volumes = batch
                .column(8)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let _trade_counts = batch
                .column(9)
                .as_any()
                .downcast_ref::<UInt64Array>()
                .unwrap();
            let _vwaps = batch
                .column(10)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let _bid_volumes = batch
                .column(11)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();
            let _ask_volumes = batch
                .column(12)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap();

            for i in 0..batch.num_rows() {
                let timestamp_ns = timestamps.value(i);
                let timestamp = match Utc.timestamp_nanos_opt(timestamp_ns).single() {
                    Some(ts) => ts,
                    None => continue, // Skip invalid timestamps
                };

                // Filter by time range
                if let Some(r) = range {
                    if !r.contains(timestamp) {
                        continue;
                    }
                }

                let timeframe_str = timeframes.value(i);
                let timeframe = timeframe_str
                    .parse::<Timeframe>()
                    .unwrap_or(Timeframe::Minute1);

                bars.push(Bar::new(
                    symbols.value(i).to_string(),
                    exchanges.value(i).to_string(),
                    timeframe,
                    timestamp,
                    crate::types::Price::from_scaled(opens.value(i)),
                    crate::types::Price::from_scaled(highs.value(i)),
                    crate::types::Price::from_scaled(lows.value(i)),
                    crate::types::Price::from_scaled(closes.value(i)),
                    crate::types::Volume::from_scaled(volumes.value(i)),
                ));
            }
        }

        Ok(bars)
    }
}

#[cfg(feature = "storage-parquet")]
#[async_trait]
impl TimeSeriesStorage for ParquetStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::Parquet
    }

    async fn initialize(&self) -> Result<()> {
        info!("Initializing Parquet storage at {:?}", self.base_path);
        Ok(())
    }

    async fn health_check(&self) -> bool {
        self.base_path.exists()
    }

    async fn stats(&self) -> Result<StorageStats> {
        let mut stats = StorageStats::default();

        // Walk the directory and count files/estimate size
        let mut entries = fs::read_dir(&self.base_path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read storage dir: {}", e)))?;

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read entry: {}", e)))?
        {
            let metadata = entry
                .metadata()
                .await
                .map_err(|e| DataError::StorageError(format!("Failed to get metadata: {}", e)))?;
            stats.size_bytes += metadata.len();

            if metadata.is_file()
                && entry
                    .path()
                    .extension()
                    .map(|e| e == "parquet")
                    .unwrap_or(false)
            {
                // Could read file metadata for row count
                stats.total_bars += 1000; // Estimate
            }
        }

        Ok(stats)
    }

    async fn write_bars(&self, bars: &[Bar]) -> Result<usize> {
        if bars.is_empty() {
            return Ok(0);
        }

        // Group by partition
        let mut partitions: HashMap<PathBuf, Vec<Bar>> = HashMap::new();

        for bar in bars {
            let date = bar
                .timestamp
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc();
            let path = self.partition_file(&bar.symbol, bar.timeframe, date);
            partitions.entry(path).or_default().push(bar.clone());
        }

        // Write each partition
        for (path, partition_bars) in partitions {
            let batch = self.bars_to_batch(&partition_bars)?;
            self.write_batch(&path, batch).await?;
        }

        debug!("Written {} bars to Parquet storage", bars.len());
        Ok(bars.len())
    }

    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>> {
        let mut all_bars = Vec::new();

        // Determine date range to scan
        let start_date = options
            .time_range
            .as_ref()
            .map(|r| r.start.date_naive())
            .unwrap_or_else(|| Utc::now().date_naive() - chrono::Duration::days(30));
        let end_date = options
            .time_range
            .as_ref()
            .map(|r| r.end.date_naive())
            .unwrap_or_else(|| Utc::now().date_naive());

        let mut current = start_date;
        while current <= end_date {
            let date_dt = current.and_hms_opt(0, 0, 0).unwrap().and_utc();
            let path = self.partition_file(symbol, timeframe, date_dt);

            if path.exists() {
                let bars = self
                    .read_partition(&path, options.time_range.as_ref())
                    .await?;
                all_bars.extend(bars);
            }

            current += chrono::Duration::days(1);
        }

        // Sort
        if options.ascending {
            all_bars.sort_by_key(|b| b.timestamp);
        } else {
            all_bars.sort_by_key(|b| std::cmp::Reverse(b.timestamp));
        }

        // Apply offset and limit
        if options.offset > 0 {
            if options.offset >= all_bars.len() {
                return Ok(Vec::new());
            }
            all_bars = all_bars[options.offset..].to_vec();
        }

        if let Some(limit) = options.limit {
            all_bars.truncate(limit);
        }

        Ok(all_bars)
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
            if !bars.is_empty() {
                result.insert(symbol.clone(), bars);
            }
        }

        Ok(result)
    }

    async fn delete_bars(
        &self,
        _symbol: &str,
        _timeframe: Timeframe,
        _range: &TimeRange,
    ) -> Result<usize> {
        // For Parquet, we'd need to rewrite files - not implemented for MVP
        warn!("Delete bars not fully implemented for Parquet storage");
        Ok(0)
    }

    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>> {
        let mut timeframes = std::collections::HashSet::new();
        let symbol_path = self.base_path.join(symbol);

        if !symbol_path.exists() {
            return Ok(Vec::new());
        }

        let mut entries = fs::read_dir(&symbol_path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read symbol dir: {}", e)))?;

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read entry: {}", e)))?
        {
            if entry
                .file_type()
                .await
                .map(|ft| ft.is_dir())
                .unwrap_or(false)
            {
                if let Some(name) = entry.file_name().to_str() {
                    if let Ok(tf) = name.parse::<Timeframe>() {
                        timeframes.insert(tf);
                    }
                }
            }
        }

        Ok(timeframes.into_iter().collect())
    }

    async fn get_symbols(&self) -> Result<Vec<String>> {
        let mut symbols = Vec::new();
        let mut entries = fs::read_dir(&self.base_path)
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read base dir: {}", e)))?;

        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(|e| DataError::StorageError(format!("Failed to read entry: {}", e)))?
        {
            if entry
                .file_type()
                .await
                .map(|ft| ft.is_dir())
                .unwrap_or(false)
            {
                if let Some(name) = entry.file_name().to_str() {
                    symbols.push(name.to_string());
                }
            }
        }

        symbols.sort();
        Ok(symbols)
    }

    // Tick operations (not implemented for Parquet in MVP)
    async fn write_ticks(&self, _ticks: &[Tick]) -> Result<usize> {
        Err(DataError::unsupported("parquet", "write_ticks"))
    }

    async fn read_ticks(&self, _symbol: &str, _options: &QueryOptions) -> Result<Vec<Tick>> {
        Err(DataError::unsupported("parquet", "read_ticks"))
    }

    async fn delete_ticks(&self, _symbol: &str, _range: &TimeRange) -> Result<usize> {
        Err(DataError::unsupported("parquet", "delete_ticks"))
    }

    // Quote operations (not implemented for Parquet in MVP)
    async fn write_quotes(&self, _quotes: &[Quote]) -> Result<usize> {
        Err(DataError::unsupported("parquet", "write_quotes"))
    }

    async fn read_latest_quote(&self, _symbol: &str) -> Result<Option<Quote>> {
        Err(DataError::unsupported("parquet", "read_latest_quote"))
    }

    async fn read_quotes(&self, _symbol: &str, _options: &QueryOptions) -> Result<Vec<Quote>> {
        Err(DataError::unsupported("parquet", "read_quotes"))
    }

    // Order book operations
    async fn write_order_book(&self, _order_book: &OrderBook) -> Result<()> {
        Err(DataError::unsupported("parquet", "write_order_book"))
    }

    async fn read_latest_order_book(&self, _symbol: &str) -> Result<Option<OrderBook>> {
        Err(DataError::unsupported("parquet", "read_latest_order_book"))
    }

    // Symbol info operations
    async fn write_symbol_info(&self, _info: &SymbolInfo) -> Result<()> {
        Err(DataError::unsupported("parquet", "write_symbol_info"))
    }

    async fn read_symbol_info(&self, _symbol: &str) -> Result<Option<SymbolInfo>> {
        Err(DataError::unsupported("parquet", "read_symbol_info"))
    }

    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>> {
        Err(DataError::unsupported("parquet", "read_all_symbol_info"))
    }

    async fn compact(&self) -> Result<()> {
        // Could implement partition compaction here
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
