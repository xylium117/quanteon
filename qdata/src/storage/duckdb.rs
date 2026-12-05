//! DuckDB storage (feature-gated).

#[cfg(feature = "storage-duckdb")]
use async_trait::async_trait;
#[cfg(feature = "storage-duckdb")]
use chrono::{DateTime, Utc};
#[cfg(feature = "storage-duckdb")]
use duckdb::{params, Connection, OptionalExt};
#[cfg(feature = "storage-duckdb")]
use std::collections::HashMap;
#[cfg(feature = "storage-duckdb")]
use std::path::PathBuf;
#[cfg(feature = "storage-duckdb")]
use std::sync::Arc;
#[cfg(feature = "storage-duckdb")]
use tokio::sync::Mutex;
#[cfg(feature = "storage-duckdb")]
use tracing::{debug, info};

#[cfg(feature = "storage-duckdb")]
use crate::error::{DataError, Result};
#[cfg(feature = "storage-duckdb")]
use crate::storage::{
    QueryOptions, StorageBackend, StorageConfig, StorageStats, TimeSeriesStorage,
};
#[cfg(feature = "storage-duckdb")]
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

#[cfg(feature = "storage-duckdb")]
/// DuckDB storage implementation.
pub struct DuckDBStorage {
    #[allow(dead_code)]
    config: StorageConfig,
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

#[cfg(feature = "storage-duckdb")]
impl DuckDBStorage {
    /// Create a new DuckDB storage.
    pub fn new(path: &str, config: StorageConfig) -> Result<Self> {
        let db_path = PathBuf::from(path);

        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DataError::ConfigError(format!("Failed to create storage directory: {}", e))
            })?;
        }

        let conn = Connection::open(&db_path)
            .map_err(|e| DataError::StorageError(format!("Failed to open DuckDB: {}", e)))?;

        let storage = Self {
            config,
            db_path: db_path.clone(),
            conn: Arc::new(Mutex::new(conn)),
        };

        // Initialize schema
        storage.init_schema()?;

        Ok(storage)
    }

    /// Initialize database schema.
    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.blocking_lock();

        // Bars table
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS bars (
                symbol VARCHAR NOT NULL,
                exchange VARCHAR NOT NULL,
                timeframe VARCHAR NOT NULL,
                timestamp TIMESTAMP NOT NULL,
                open BIGINT NOT NULL,
                high BIGINT NOT NULL,
                low BIGINT NOT NULL,
                close BIGINT NOT NULL,
                volume BIGINT NOT NULL,
                trade_count BIGINT,
                vwap BIGINT,
                bid_volume BIGINT,
                ask_volume BIGINT,
                PRIMARY KEY (symbol, timeframe, timestamp)
            );

            CREATE INDEX IF NOT EXISTS idx_bars_symbol_timeframe ON bars (symbol, timeframe);
            CREATE INDEX IF NOT EXISTS idx_bars_timestamp ON bars (timestamp);
        "#,
        )
        .map_err(|e| DataError::StorageError(format!("Failed to create bars table: {}", e)))?;

        // Ticks table
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS ticks (
                symbol VARCHAR NOT NULL,
                exchange VARCHAR NOT NULL,
                timestamp TIMESTAMP NOT NULL,
                price BIGINT NOT NULL,
                volume BIGINT NOT NULL,
                direction VARCHAR NOT NULL,
                trade_id VARCHAR,
                aggressor VARCHAR,
                PRIMARY KEY (symbol, timestamp, trade_id)
            );

            CREATE INDEX IF NOT EXISTS idx_ticks_symbol_timestamp ON ticks (symbol, timestamp);
        "#,
        )
        .map_err(|e| DataError::StorageError(format!("Failed to create ticks table: {}", e)))?;

        // Quotes table
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS quotes (
                symbol VARCHAR NOT NULL,
                exchange VARCHAR NOT NULL,
                timestamp TIMESTAMP NOT NULL,
                bid_price BIGINT NOT NULL,
                bid_volume BIGINT NOT NULL,
                ask_price BIGINT NOT NULL,
                ask_volume BIGINT NOT NULL,
                bid_exchange VARCHAR,
                ask_exchange VARCHAR,
                PRIMARY KEY (symbol, timestamp)
            );

            CREATE INDEX IF NOT EXISTS idx_quotes_symbol_timestamp ON quotes (symbol, timestamp);
        "#,
        )
        .map_err(|e| DataError::StorageError(format!("Failed to create quotes table: {}", e)))?;

        // Order books table
        conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS order_books (
                symbol VARCHAR NOT NULL,
                exchange VARCHAR NOT NULL,
                timestamp TIMESTAMP NOT NULL,
                bids JSON NOT NULL,
                asks JSON NOT NULL,
                sequence BIGINT,
                PRIMARY KEY (symbol, timestamp)
            );

            CREATE INDEX IF NOT EXISTS idx_order_books_symbol_timestamp ON order_books (symbol, timestamp);
        "#).map_err(|e| DataError::StorageError(format!("Failed to create order_books table: {}", e)))?;

        // Symbol info table
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS symbol_info (
                symbol VARCHAR PRIMARY KEY,
                exchange VARCHAR NOT NULL,
                name VARCHAR,
                asset_class VARCHAR NOT NULL,
                base_currency VARCHAR,
                quote_currency VARCHAR,
                tick_size BIGINT,
                lot_size BIGINT,
                max_order_size BIGINT,
                trading_hours VARCHAR,
                active BOOLEAN NOT NULL DEFAULT true,
                contract_type VARCHAR,
                expiration TIMESTAMP,
                strike BIGINT,
                option_type VARCHAR,
                underlying VARCHAR
            );
        "#,
        )
        .map_err(|e| {
            DataError::StorageError(format!("Failed to create symbol_info table: {}", e))
        })?;

        Ok(())
    }

    /// Convert timeframe to string.
    fn timeframe_to_str(tf: Timeframe) -> String {
        tf.name().to_string()
    }

    /// Convert string to timeframe.
    fn str_to_timeframe(s: &str) -> Timeframe {
        s.parse().unwrap_or(Timeframe::Minute1)
    }
}

#[cfg(feature = "storage-duckdb")]
#[async_trait]
impl TimeSeriesStorage for DuckDBStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::DuckDB
    }

    async fn initialize(&self) -> Result<()> {
        info!("Initializing DuckDB storage at {:?}", self.db_path);
        // Schema already initialized in new()
        Ok(())
    }

    async fn health_check(&self) -> bool {
        let conn = self.conn.lock().await;
        conn.execute("SELECT 1", []).is_ok()
    }

    async fn stats(&self) -> Result<StorageStats> {
        let conn = self.conn.lock().await;
        let mut stats = StorageStats::default();

        // Count bars
        stats.total_bars = conn
            .query_row("SELECT COUNT(*) FROM bars", [], |row| row.get(0))
            .unwrap_or(0);

        // Count ticks
        stats.total_ticks = conn
            .query_row("SELECT COUNT(*) FROM ticks", [], |row| row.get(0))
            .unwrap_or(0);

        // Count quotes
        stats.total_quotes = conn
            .query_row("SELECT COUNT(*) FROM quotes", [], |row| row.get(0))
            .unwrap_or(0);

        // Unique symbols
        stats.unique_symbols = conn
            .query_row("SELECT COUNT(DISTINCT symbol) FROM bars", [], |row| {
                row.get(0)
            })
            .unwrap_or(0);

        // Unique timeframes
        stats.unique_timeframes = conn
            .query_row("SELECT COUNT(DISTINCT timeframe) FROM bars", [], |row| {
                row.get(0)
            })
            .unwrap_or(0);

        // Timestamp range
        let earliest: Option<String> = conn
            .query_row("SELECT MIN(timestamp) FROM bars", [], |row| row.get(0))
            .optional()
            .unwrap_or(None)
            .flatten();

        let latest: Option<String> = conn
            .query_row("SELECT MAX(timestamp) FROM bars", [], |row| row.get(0))
            .optional()
            .unwrap_or(None)
            .flatten();

        if let Some(ts) = earliest {
            stats.earliest_timestamp = DateTime::parse_from_rfc3339(&ts)
                .map(|dt| dt.with_timezone(&Utc))
                .ok();
        }
        if let Some(ts) = latest {
            stats.latest_timestamp = DateTime::parse_from_rfc3339(&ts)
                .map(|dt| dt.with_timezone(&Utc))
                .ok();
        }

        // Database file size
        if let Ok(metadata) = std::fs::metadata(&self.db_path) {
            stats.size_bytes = metadata.len();
        }

        Ok(stats)
    }

    // Bar operations

    async fn write_bars(&self, bars: &[Bar]) -> Result<usize> {
        if bars.is_empty() {
            return Ok(0);
        }

        let mut conn = self.conn.lock().await;
        let tx = conn
            .transaction()
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut written = 0;
        for bar in bars {
            let tf_str = Self::timeframe_to_str(bar.timeframe);
            let timestamp_str = bar.timestamp.to_rfc3339();

            tx.execute(
                r#"
                INSERT OR REPLACE INTO bars
                (symbol, exchange, timeframe, timestamp, open, high, low, close, volume, trade_count, vwap, bid_volume, ask_volume)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    bar.symbol,
                    bar.exchange,
                    tf_str,
                    timestamp_str,
                    bar.open.raw(),
                    bar.high.raw(),
                    bar.low.raw(),
                    bar.close.raw(),
                    bar.volume.raw(),
                    bar.trade_count.map(|v| v as i64),
                    bar.vwap.map(|p| p.raw()),
                    bar.bid_volume.map(|v| v.raw()),
                    bar.ask_volume.map(|v| v.raw()),
                ],
            ).map_err(|e| DataError::StorageError(e.to_string()))?;

            written += 1;
        }

        tx.commit()
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        debug!("Written {} bars to DuckDB", written);
        Ok(written)
    }

    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>> {
        let conn = self.conn.lock().await;
        let tf_str = Self::timeframe_to_str(timeframe);

        let mut query = String::from(
            "SELECT symbol, exchange, timeframe, timestamp, open, high, low, close, volume, trade_count, vwap, bid_volume, ask_volume
             FROM bars WHERE symbol = ? AND timeframe = ?"
        );

        let mut params: Vec<Box<dyn duckdb::ToSql>> =
            vec![Box::new(symbol.to_string()), Box::new(tf_str.clone())];

        if let Some(range) = &options.time_range {
            query.push_str(" AND timestamp >= ? AND timestamp < ?");
            params.push(Box::new(range.start.to_rfc3339()));
            params.push(Box::new(range.end.to_rfc3339()));
        }

        query.push_str(if options.ascending {
            " ORDER BY timestamp ASC"
        } else {
            " ORDER BY timestamp DESC"
        });

        if let Some(limit) = options.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        if options.offset > 0 {
            query.push_str(&format!(" OFFSET {}", options.offset));
        }

        let mut stmt = conn
            .prepare(&query)
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        let params_ref: Vec<&dyn duckdb::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        let bars_iter = stmt
            .query_map(&params_ref[..], |row| {
                Ok(Bar::new(
                    row.get(0)?,
                    row.get(1)?,
                    Self::str_to_timeframe(&row.get::<_, String>(2)?),
                    DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    crate::types::Price::from_scaled(row.get(4)?),
                    crate::types::Price::from_scaled(row.get(5)?),
                    crate::types::Price::from_scaled(row.get(6)?),
                    crate::types::Price::from_scaled(row.get(7)?),
                    crate::types::Volume::from_scaled(row.get(8)?),
                ))
            })
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut bars = Vec::new();
        for bar in bars_iter {
            bars.push(bar.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        if !options.ascending {
            bars.reverse();
        }

        Ok(bars)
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
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
    ) -> Result<usize> {
        let conn = self.conn.lock().await;
        let tf_str = Self::timeframe_to_str(timeframe);

        let deleted = conn.execute(
            "DELETE FROM bars WHERE symbol = ? AND timeframe = ? AND timestamp >= ? AND timestamp < ?",
            params![symbol, tf_str, range.start.to_rfc3339(), range.end.to_rfc3339()],
        ).map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(deleted)
    }

    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn
            .prepare("SELECT DISTINCT timeframe FROM bars WHERE symbol = ?")
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let timeframes = stmt
            .query_map(params![symbol], |row| {
                Ok(Self::str_to_timeframe(&row.get::<_, String>(0)?))
            })
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut result = Vec::new();
        for tf in timeframes {
            result.push(tf.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        Ok(result)
    }

    async fn get_symbols(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn
            .prepare("SELECT DISTINCT symbol FROM bars ORDER BY symbol")
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let symbols = stmt
            .query_map([], |row| row.get(0))
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut result = Vec::new();
        for sym in symbols {
            result.push(sym.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        Ok(result)
    }

    // Tick operations

    async fn write_ticks(&self, ticks: &[Tick]) -> Result<usize> {
        if ticks.is_empty() {
            return Ok(0);
        }

        let mut conn = self.conn.lock().await;
        let tx = conn
            .transaction()
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut written = 0;
        for tick in ticks {
            let timestamp_str = tick.timestamp.to_rfc3339();
            let trade_id = tick.trade_id.as_deref().unwrap_or("");
            let aggressor = format!("{:?}", tick.aggressor).to_lowercase();

            tx.execute(
                r#"
                INSERT OR REPLACE INTO ticks
                (symbol, exchange, timestamp, price, volume, direction, trade_id, aggressor)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    tick.symbol,
                    tick.exchange,
                    timestamp_str,
                    tick.price.raw(),
                    tick.volume.raw(),
                    format!("{:?}", tick.direction),
                    trade_id,
                    aggressor,
                ],
            )
            .map_err(|e| DataError::StorageError(e.to_string()))?;

            written += 1;
        }

        tx.commit()
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        Ok(written)
    }

    async fn read_ticks(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Tick>> {
        let conn = self.conn.lock().await;

        let mut query = String::from(
            "SELECT symbol, exchange, timestamp, price, volume, direction, trade_id, aggressor
             FROM ticks WHERE symbol = ?",
        );

        let mut params: Vec<Box<dyn duckdb::ToSql>> = vec![Box::new(symbol.to_string())];

        if let Some(range) = &options.time_range {
            query.push_str(" AND timestamp >= ? AND timestamp < ?");
            params.push(Box::new(range.start.to_rfc3339()));
            params.push(Box::new(range.end.to_rfc3339()));
        }

        query.push_str(if options.ascending {
            " ORDER BY timestamp ASC"
        } else {
            " ORDER BY timestamp DESC"
        });

        if let Some(limit) = options.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        if options.offset > 0 {
            query.push_str(&format!(" OFFSET {}", options.offset));
        }

        let mut stmt = conn
            .prepare(&query)
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        let params_ref: Vec<&dyn duckdb::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        let ticks_iter = stmt
            .query_map(&params_ref[..], |row| {
                let direction_str: String = row.get(5)?;
                let direction = match direction_str.as_str() {
                    "Buy" => crate::types::TradeDirection::Buy,
                    "Sell" => crate::types::TradeDirection::Sell,
                    _ => crate::types::TradeDirection::Unknown,
                };

                let _aggressor_str: String = row.get(7)?;
                let _aggressor = match _aggressor_str.as_str() {
                    "bid" => Some(crate::types::Side::Bid),
                    "ask" => Some(crate::types::Side::Ask),
                    _ => None,
                };

                Ok(crate::types::Tick::new(
                    row.get(0)?,
                    row.get(1)?,
                    DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    crate::types::Price::from_scaled(row.get(3)?),
                    crate::types::Volume::from_scaled(row.get(4)?),
                    direction,
                ))
            })
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut ticks = Vec::new();
        for tick in ticks_iter {
            ticks.push(tick.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        if !options.ascending {
            ticks.reverse();
        }

        Ok(ticks)
    }

    async fn delete_ticks(&self, symbol: &str, range: &TimeRange) -> Result<usize> {
        let conn = self.conn.lock().await;

        let deleted = conn
            .execute(
                "DELETE FROM ticks WHERE symbol = ? AND timestamp >= ? AND timestamp < ?",
                params![symbol, range.start.to_rfc3339(), range.end.to_rfc3339()],
            )
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(deleted)
    }

    // Quote operations

    async fn write_quotes(&self, quotes: &[Quote]) -> Result<usize> {
        if quotes.is_empty() {
            return Ok(0);
        }

        let mut conn = self.conn.lock().await;
        let tx = conn
            .transaction()
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut written = 0;
        for quote in quotes {
            let timestamp_str = quote.timestamp.to_rfc3339();

            tx.execute(
                r#"
                INSERT OR REPLACE INTO quotes
                (symbol, exchange, timestamp, bid_price, bid_volume, ask_price, ask_volume, bid_exchange, ask_exchange)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    quote.symbol,
                    quote.exchange,
                    timestamp_str,
                    quote.bid_price.raw(),
                    quote.bid_volume.raw(),
                    quote.ask_price.raw(),
                    quote.ask_volume.raw(),
                    quote.bid_exchange.as_deref(),
                    quote.ask_exchange.as_deref(),
                ],
            ).map_err(|e| DataError::StorageError(e.to_string()))?;

            written += 1;
        }

        tx.commit()
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        Ok(written)
    }

    async fn read_latest_quote(&self, symbol: &str) -> Result<Option<Quote>> {
        let conn = self.conn.lock().await;

        let result = conn.query_row(
            r#"
            SELECT symbol, exchange, timestamp, bid_price, bid_volume, ask_price, ask_volume, bid_exchange, ask_exchange
            FROM quotes WHERE symbol = ? ORDER BY timestamp DESC LIMIT 1
            "#,
            params![symbol],
            |row| {
                Ok(Quote::new(
                    row.get(0)?,
                    row.get(1)?,
                    DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    crate::types::Price::from_scaled(row.get(3)?),
                    crate::types::Volume::from_scaled(row.get(4)?),
                    crate::types::Price::from_scaled(row.get(5)?),
                    crate::types::Volume::from_scaled(row.get(6)?),
                ))
            },
        ).optional().map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(result)
    }

    async fn read_quotes(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Quote>> {
        let conn = self.conn.lock().await;

        let mut query = String::from(
            "SELECT symbol, exchange, timestamp, bid_price, bid_volume, ask_price, ask_volume, bid_exchange, ask_exchange
             FROM quotes WHERE symbol = ?"
        );

        let mut params: Vec<Box<dyn duckdb::ToSql>> = vec![Box::new(symbol.to_string())];

        if let Some(range) = &options.time_range {
            query.push_str(" AND timestamp >= ? AND timestamp < ?");
            params.push(Box::new(range.start.to_rfc3339()));
            params.push(Box::new(range.end.to_rfc3339()));
        }

        query.push_str(if options.ascending {
            " ORDER BY timestamp ASC"
        } else {
            " ORDER BY timestamp DESC"
        });

        if let Some(limit) = options.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        if options.offset > 0 {
            query.push_str(&format!(" OFFSET {}", options.offset));
        }

        let mut stmt = conn
            .prepare(&query)
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        let params_ref: Vec<&dyn duckdb::ToSql> = params.iter().map(|p| p.as_ref()).collect();

        let quotes_iter = stmt
            .query_map(&params_ref[..], |row| {
                Ok(Quote::new(
                    row.get(0)?,
                    row.get(1)?,
                    DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    crate::types::Price::from_scaled(row.get(3)?),
                    crate::types::Volume::from_scaled(row.get(4)?),
                    crate::types::Price::from_scaled(row.get(5)?),
                    crate::types::Volume::from_scaled(row.get(6)?),
                ))
            })
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut quotes = Vec::new();
        for quote in quotes_iter {
            quotes.push(quote.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        if !options.ascending {
            quotes.reverse();
        }

        Ok(quotes)
    }

    // Order book operations

    async fn write_order_book(&self, order_book: &OrderBook) -> Result<()> {
        let conn = self.conn.lock().await;
        let timestamp_str = order_book.timestamp.to_rfc3339();

        let bids_json = serde_json::to_string(&order_book.bids)
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        let asks_json = serde_json::to_string(&order_book.asks)
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        conn.execute(
            r#"
            INSERT OR REPLACE INTO order_books (symbol, exchange, timestamp, bids, asks, sequence)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
            params![
                order_book.symbol,
                order_book.exchange,
                timestamp_str,
                bids_json,
                asks_json,
                order_book.sequence.map(|v| v as i64),
            ],
        )
        .map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(())
    }

    async fn read_latest_order_book(&self, symbol: &str) -> Result<Option<OrderBook>> {
        let conn = self.conn.lock().await;

        let result = conn.query_row(
            "SELECT symbol, exchange, timestamp, bids, asks, sequence FROM order_books WHERE symbol = ? ORDER BY timestamp DESC LIMIT 1",
            params![symbol],
            |row| {
                let bids_json: String = row.get(3)?;
                let asks_json: String = row.get(4)?;

                let bids: Vec<crate::types::OrderBookLevel> = serde_json::from_str(&bids_json).unwrap_or_default();
                let asks: Vec<crate::types::OrderBookLevel> = serde_json::from_str(&asks_json).unwrap_or_default();

                Ok(OrderBook::new(
                    row.get(0)?,
                    row.get(1)?,
                    DateTime::parse_from_rfc3339(&row.get::<_, String>(2)?)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    bids,
                    asks,
                ))
            },
        ).optional().map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(result)
    }

    // Symbol info operations

    async fn write_symbol_info(&self, info: &SymbolInfo) -> Result<()> {
        let conn = self.conn.lock().await;

        conn.execute(
            r#"
            INSERT OR REPLACE INTO symbol_info
            (symbol, exchange, name, asset_class, base_currency, quote_currency, tick_size, lot_size, max_order_size, trading_hours, active, contract_type, expiration, strike, option_type, underlying)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                info.symbol,
                info.exchange,
                info.name.as_deref(),
                format!("{:?}", info.asset_class),
                info.base_currency.as_deref(),
                info.quote_currency.as_deref(),
                info.tick_size.map(|p| p.raw()),
                info.lot_size.map(|v| v.raw()),
                info.max_order_size.map(|v| v.raw()),
                info.trading_hours.as_deref(),
                info.active,
                info.contract_type.map(|c| format!("{:?}", c)),
                info.expiration.map(|dt| dt.to_rfc3339()),
                info.strike.map(|p| p.raw()),
                info.option_type.map(|o| format!("{:?}", o)),
                info.underlying.as_deref(),
            ],
        ).map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(())
    }

    async fn read_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        let conn = self.conn.lock().await;

        let result = conn.query_row(
            "SELECT symbol, exchange, name, asset_class, base_currency, quote_currency, tick_size, lot_size, max_order_size, trading_hours, active, contract_type, expiration, strike, option_type, underlying FROM symbol_info WHERE symbol = ?",
            params![symbol],
            |row| {
                let asset_class_str: String = row.get(3)?;
                let asset_class = match asset_class_str.as_str() {
                    "Equity" => crate::types::AssetClass::Equity,
                    "Etf" => crate::types::AssetClass::Etf,
                    "Forex" => crate::types::AssetClass::Forex,
                    "Crypto" => crate::types::AssetClass::Crypto,
                    "Futures" => crate::types::AssetClass::Futures,
                    "Options" => crate::types::AssetClass::Options,
                    "Bond" => crate::types::AssetClass::Bond,
                    "Commodity" => crate::types::AssetClass::Commodity,
                    "Index" => crate::types::AssetClass::Index,
                    "MutualFund" => crate::types::AssetClass::MutualFund,
                    _ => crate::types::AssetClass::Other,
                };

                Ok(SymbolInfo {
                    symbol: row.get(0)?,
                    exchange: row.get(1)?,
                    name: row.get(2)?,
                    asset_class,
                    base_currency: row.get(4)?,
                    quote_currency: row.get(5)?,
                    tick_size: row.get::<_, Option<i64>>(6)?.map(crate::types::Price::from_scaled),
                    lot_size: row.get::<_, Option<i64>>(7)?.map(crate::types::Volume::from_scaled),
                    max_order_size: row.get::<_, Option<i64>>(8)?.map(crate::types::Volume::from_scaled),
                    trading_hours: row.get(9)?,
                    active: row.get(10)?,
                    contract_type: row.get::<_, Option<String>>(11)?.and_then(|s| s.parse().ok()),
                    expiration: row.get::<_, Option<String>>(12)?.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|dt| dt.with_timezone(&Utc)),
                    strike: row.get::<_, Option<i64>>(13)?.map(crate::types::Price::from_scaled),
                    option_type: row.get::<_, Option<String>>(14)?.and_then(|s| s.parse().ok()),
                    underlying: row.get(15)?,
                })
            },
        ).optional().map_err(|e| DataError::StorageError(e.to_string()))?;

        Ok(result)
    }

    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>> {
        let conn = self.conn.lock().await;

        let mut stmt = conn.prepare(
            "SELECT symbol, exchange, name, asset_class, base_currency, quote_currency, tick_size, lot_size, max_order_size, trading_hours, active, contract_type, expiration, strike, option_type, underlying FROM symbol_info"
        ).map_err(|e| DataError::StorageError(e.to_string()))?;

        let infos = stmt
            .query_map([], |row| {
                let asset_class_str: String = row.get(3)?;
                let asset_class = match asset_class_str.as_str() {
                    "Equity" => crate::types::AssetClass::Equity,
                    "Etf" => crate::types::AssetClass::Etf,
                    "Forex" => crate::types::AssetClass::Forex,
                    "Crypto" => crate::types::AssetClass::Crypto,
                    "Futures" => crate::types::AssetClass::Futures,
                    "Options" => crate::types::AssetClass::Options,
                    "Bond" => crate::types::AssetClass::Bond,
                    "Commodity" => crate::types::AssetClass::Commodity,
                    "Index" => crate::types::AssetClass::Index,
                    "MutualFund" => crate::types::AssetClass::MutualFund,
                    _ => crate::types::AssetClass::Other,
                };

                Ok(SymbolInfo {
                    symbol: row.get(0)?,
                    exchange: row.get(1)?,
                    name: row.get(2)?,
                    asset_class,
                    base_currency: row.get(4)?,
                    quote_currency: row.get(5)?,
                    tick_size: row
                        .get::<_, Option<i64>>(6)?
                        .map(crate::types::Price::from_scaled),
                    lot_size: row
                        .get::<_, Option<i64>>(7)?
                        .map(crate::types::Volume::from_scaled),
                    max_order_size: row
                        .get::<_, Option<i64>>(8)?
                        .map(crate::types::Volume::from_scaled),
                    trading_hours: row.get(9)?,
                    active: row.get(10)?,
                    contract_type: row
                        .get::<_, Option<String>>(11)?
                        .and_then(|s| s.parse().ok()),
                    expiration: row
                        .get::<_, Option<String>>(12)?
                        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                        .map(|dt| dt.with_timezone(&Utc)),
                    strike: row
                        .get::<_, Option<i64>>(13)?
                        .map(crate::types::Price::from_scaled),
                    option_type: row
                        .get::<_, Option<String>>(14)?
                        .and_then(|s| s.parse().ok()),
                    underlying: row.get(15)?,
                })
            })
            .map_err(|e| DataError::StorageError(e.to_string()))?;

        let mut result = Vec::new();
        for info in infos {
            result.push(info.map_err(|e| DataError::StorageError(e.to_string()))?);
        }

        Ok(result)
    }

    // Maintenance

    async fn compact(&self) -> Result<()> {
        let conn = self.conn.lock().await;
        conn.execute("PRAGMA optimize", [])
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        conn.execute("VACUUM", [])
            .map_err(|e| DataError::StorageError(e.to_string()))?;
        Ok(())
    }

    async fn flush(&self) -> Result<()> {
        // DuckDB is ACID, no explicit flush needed
        Ok(())
    }

    async fn close(&self) -> Result<()> {
        info!("Closing DuckDB storage");
        // Connection closes on drop
        Ok(())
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
