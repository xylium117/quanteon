//! In-memory time-series storage (default, zero dependencies).

use std::collections::{BTreeMap, HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use parking_lot::RwLock;
use tracing::{debug, info};

use crate::error::Result;
use crate::storage::{QueryOptions, StorageBackend, StorageStats, TimeSeriesStorage};
use crate::types::{Bar, OrderBook, Quote, SymbolInfo, Tick, TimeRange, Timeframe};

/// In-memory storage implementation.
pub struct MemoryStorage {
    /// Bars: symbol -> timeframe -> timestamp -> Bar
    bars: DashMap<String, DashMap<Timeframe, BTreeMap<i64, Bar>>>,
    /// Ticks: symbol -> timestamp -> Tick
    ticks: DashMap<String, BTreeMap<i64, Tick>>,
    /// Quotes: symbol -> timestamp -> Quote
    quotes: DashMap<String, BTreeMap<i64, Quote>>,
    /// Latest quote per symbol.
    latest_quotes: DashMap<String, Quote>,
    /// Order books: symbol -> OrderBook
    order_books: DashMap<String, OrderBook>,
    /// Symbol info: symbol -> SymbolInfo
    symbol_info: DashMap<String, SymbolInfo>,
    /// Statistics.
    stats: RwLock<StorageStats>,
    /// Write count for stats.
    write_count: RwLock<u64>,
}

impl MemoryStorage {
    /// Create a new in-memory storage.
    pub fn new() -> Self {
        Self {
            bars: DashMap::new(),
            ticks: DashMap::new(),
            quotes: DashMap::new(),
            latest_quotes: DashMap::new(),
            order_books: DashMap::new(),
            symbol_info: DashMap::new(),
            stats: RwLock::new(StorageStats::default()),
            write_count: RwLock::new(0),
        }
    }

    /// Update statistics.
    fn update_stats(&self, bars_written: usize, ticks_written: usize, quotes_written: usize) {
        let mut stats = self.stats.write();
        let mut write_count = self.write_count.write();

        *write_count += 1;
        stats.total_bars += bars_written as u64;
        stats.total_ticks += ticks_written as u64;
        stats.total_quotes += quotes_written as u64;

        // Update symbols count
        stats.unique_symbols =
            self.bars.len() + self.ticks.len() + self.quotes.len() + self.symbol_info.len();

        // Update timeframes count
        let mut timeframes = HashSet::new();
        for entry in self.bars.iter() {
            for tf_entry in entry.value().iter() {
                timeframes.insert(*tf_entry.key());
            }
        }
        stats.unique_timeframes = timeframes.len();

        // Update timestamp range
        let mut earliest: Option<DateTime<Utc>> = None;
        let mut latest: Option<DateTime<Utc>> = None;

        for entry in self.bars.iter() {
            for tf_entry in entry.value().iter() {
                for bar in tf_entry.value().values() {
                    if earliest.is_none() || bar.timestamp < earliest.unwrap() {
                        earliest = Some(bar.timestamp);
                    }
                    if latest.is_none() || bar.timestamp > latest.unwrap() {
                        latest = Some(bar.timestamp);
                    }
                }
            }
        }

        for entry in self.ticks.iter() {
            for tick in entry.value().values() {
                if earliest.is_none() || tick.timestamp < earliest.unwrap() {
                    earliest = Some(tick.timestamp);
                }
                if latest.is_none() || tick.timestamp > latest.unwrap() {
                    latest = Some(tick.timestamp);
                }
            }
        }

        for entry in self.quotes.iter() {
            for quote in entry.value().values() {
                if earliest.is_none() || quote.timestamp < earliest.unwrap() {
                    earliest = Some(quote.timestamp);
                }
                if latest.is_none() || quote.timestamp > latest.unwrap() {
                    latest = Some(quote.timestamp);
                }
            }
        }

        stats.earliest_timestamp = earliest;
        stats.latest_timestamp = latest;
    }
}

impl Default for MemoryStorage {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TimeSeriesStorage for MemoryStorage {
    fn backend(&self) -> StorageBackend {
        StorageBackend::Memory
    }

    async fn initialize(&self) -> Result<()> {
        info!("Initializing in-memory storage");
        Ok(())
    }

    async fn health_check(&self) -> bool {
        true
    }

    async fn stats(&self) -> Result<StorageStats> {
        let stats = self.stats.read().clone();
        Ok(stats)
    }

    // Bar operations

    async fn write_bars(&self, bars: &[Bar]) -> Result<usize> {
        if bars.is_empty() {
            return Ok(0);
        }

        let mut written = 0;
        for bar in bars {
            let timestamp_key = bar.timestamp.timestamp_millis();

            self.bars
                .entry(bar.symbol.clone())
                .or_default()
                .entry(bar.timeframe)
                .or_default()
                .insert(timestamp_key, bar.clone());
            written += 1;
        }

        self.update_stats(written, 0, 0);
        debug!("Written {} bars to memory storage", written);
        Ok(written)
    }

    async fn read_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        options: &QueryOptions,
    ) -> Result<Vec<Bar>> {
        let symbol_map = match self.bars.get(symbol) {
            Some(map) => map,
            None => return Ok(Vec::new()),
        };

        let tf_map = match symbol_map.get(&timeframe) {
            Some(map) => map,
            None => return Ok(Vec::new()),
        };

        let mut bars: Vec<Bar> = tf_map
            .values()
            .filter_map(|bar| {
                // Apply time range filter
                if let Some(range) = &options.time_range {
                    if !range.contains(bar.timestamp) {
                        return None;
                    }
                }

                Some(bar.clone())
            })
            .collect();

        // Sort by timestamp
        if options.ascending {
            bars.sort_by_key(|b| b.timestamp);
        } else {
            bars.sort_by_key(|b| std::cmp::Reverse(b.timestamp));
        }

        // Apply limit
        if let Some(limit) = options.limit {
            if bars.len() > limit {
                bars.truncate(limit);
            }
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
            result.insert(symbol.clone(), bars);
        }
        Ok(result)
    }

    async fn delete_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        range: &TimeRange,
    ) -> Result<usize> {
        let mut deleted = 0;

        if let Some(symbol_map) = self.bars.get_mut(symbol) {
            if let Some(mut tf_map) = symbol_map.get_mut(&timeframe) {
                let start_ms = range.start.timestamp_millis();
                let end_ms = range.end.timestamp_millis();
                let len_before = tf_map.len();
                tf_map.retain(|&ts, _| ts < start_ms || ts > end_ms);
                deleted = len_before.saturating_sub(tf_map.len());
            }
        }

        self.update_stats(0, 0, 0);
        Ok(deleted)
    }

    async fn get_timeframes(&self, symbol: &str) -> Result<Vec<Timeframe>> {
        let mut timeframes = Vec::new();
        if let Some(symbol_map) = self.bars.get(symbol) {
            for entry in symbol_map.iter() {
                timeframes.push(*entry.key());
            }
        }
        timeframes.sort();
        timeframes.dedup();
        Ok(timeframes)
    }

    async fn get_symbols(&self) -> Result<Vec<String>> {
        let mut symbols = Vec::new();
        for entry in self.bars.iter() {
            symbols.push(entry.key().clone());
        }
        for entry in self.ticks.iter() {
            if !symbols.contains(entry.key()) {
                symbols.push(entry.key().clone());
            }
        }
        for entry in self.quotes.iter() {
            if !symbols.contains(entry.key()) {
                symbols.push(entry.key().clone());
            }
        }
        symbols.sort();
        symbols.dedup();
        Ok(symbols)
    }

    // Tick operations

    async fn write_ticks(&self, ticks: &[Tick]) -> Result<usize> {
        if ticks.is_empty() {
            return Ok(0);
        }

        let mut written = 0;
        for tick in ticks {
            let timestamp_key = tick.timestamp.timestamp_millis();
            self.ticks
                .entry(tick.symbol.clone())
                .or_default()
                .insert(timestamp_key, tick.clone());
            written += 1;
        }

        self.update_stats(0, written, 0);
        debug!("Written {} ticks to memory storage", written);
        Ok(written)
    }

    async fn read_ticks(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Tick>> {
        let tick_map = match self.ticks.get(symbol) {
            Some(map) => map,
            None => return Ok(Vec::new()),
        };

        let mut ticks: Vec<Tick> = tick_map
            .values()
            .filter_map(|tick| {
                if let Some(range) = &options.time_range {
                    if !range.contains(tick.timestamp) {
                        return None;
                    }
                }

                Some(tick.clone())
            })
            .collect();

        if options.ascending {
            ticks.sort_by_key(|t| t.timestamp);
        } else {
            ticks.sort_by_key(|t| std::cmp::Reverse(t.timestamp));
        }

        if let Some(limit) = options.limit {
            if ticks.len() > limit {
                ticks.truncate(limit);
            }
        }

        Ok(ticks)
    }

    async fn delete_ticks(&self, symbol: &str, range: &TimeRange) -> Result<usize> {
        let mut deleted = 0;

        if let Some(mut tick_map) = self.ticks.get_mut(symbol) {
            let start_ms = range.start.timestamp_millis();
            let end_ms = range.end.timestamp_millis();
            let len_before = tick_map.len();
            tick_map.retain(|&ts, _| ts < start_ms || ts > end_ms);
            deleted = len_before.saturating_sub(tick_map.len());
        }

        self.update_stats(0, 0, 0);
        Ok(deleted)
    }

    // Quote operations

    async fn write_quotes(&self, quotes: &[Quote]) -> Result<usize> {
        if quotes.is_empty() {
            return Ok(0);
        }

        let mut written = 0;
        for quote in quotes {
            let timestamp_key = quote.timestamp.timestamp_millis();
            self.quotes
                .entry(quote.symbol.clone())
                .or_default()
                .insert(timestamp_key, quote.clone());
            self.latest_quotes
                .insert(quote.symbol.clone(), quote.clone());
            written += 1;
        }

        self.update_stats(0, 0, written);
        debug!("Written {} quotes to memory storage", written);
        Ok(written)
    }

    async fn read_latest_quote(&self, symbol: &str) -> Result<Option<Quote>> {
        Ok(self.latest_quotes.get(symbol).map(|q| q.clone()))
    }

    async fn read_quotes(&self, symbol: &str, options: &QueryOptions) -> Result<Vec<Quote>> {
        let quote_map = match self.quotes.get(symbol) {
            Some(map) => map,
            None => return Ok(Vec::new()),
        };

        let mut quotes: Vec<Quote> = quote_map
            .values()
            .filter_map(|quote| {
                if let Some(range) = &options.time_range {
                    if !range.contains(quote.timestamp) {
                        return None;
                    }
                }

                Some(quote.clone())
            })
            .collect();

        if options.ascending {
            quotes.sort_by_key(|q| q.timestamp);
        } else {
            quotes.sort_by_key(|q| std::cmp::Reverse(q.timestamp));
        }

        if let Some(limit) = options.limit {
            if quotes.len() > limit {
                quotes.truncate(limit);
            }
        }

        Ok(quotes)
    }

    // Order book operations

    async fn write_order_book(&self, order_book: &OrderBook) -> Result<()> {
        self.order_books
            .insert(order_book.symbol.clone(), order_book.clone());
        Ok(())
    }

    async fn read_latest_order_book(&self, symbol: &str) -> Result<Option<OrderBook>> {
        Ok(self.order_books.get(symbol).map(|ob| ob.clone()))
    }

    // Symbol info operations

    async fn write_symbol_info(&self, info: &SymbolInfo) -> Result<()> {
        self.symbol_info.insert(info.symbol.clone(), info.clone());
        Ok(())
    }

    async fn read_symbol_info(&self, symbol: &str) -> Result<Option<SymbolInfo>> {
        Ok(self.symbol_info.get(symbol).map(|s| s.clone()))
    }

    async fn read_all_symbol_info(&self) -> Result<Vec<SymbolInfo>> {
        let mut infos = Vec::new();
        for entry in self.symbol_info.iter() {
            infos.push(entry.value().clone());
        }
        Ok(infos)
    }

    // Maintenance

    async fn compact(&self) -> Result<()> {
        Ok(())
    }

    async fn flush(&self) -> Result<()> {
        Ok(())
    }

    async fn close(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Bar, Price, Timeframe, Volume};
    use chrono::{Duration, Utc};

    fn create_test_bar(symbol: &str, timeframe: Timeframe, offset_minutes: i64, price: f64) -> Bar {
        Bar::new(
            symbol.to_string(),
            "TEST".to_string(),
            timeframe,
            Utc::now() - Duration::minutes(offset_minutes),
            Price::from_f64(price),
            Price::from_f64(price + 1.0),
            Price::from_f64(price - 1.0),
            Price::from_f64(price + 0.5),
            Volume::from_f64(1000.0),
        )
    }

    #[tokio::test]
    async fn test_write_and_read_bars() {
        let storage = MemoryStorage::new();
        let bars = vec![
            create_test_bar("AAPL", Timeframe::Minute1, 10, 100.0),
            create_test_bar("AAPL", Timeframe::Minute1, 5, 101.0),
            create_test_bar("AAPL", Timeframe::Minute1, 0, 102.0),
        ];

        let written = storage.write_bars(&bars).await.unwrap();
        assert_eq!(written, 3);

        let options = QueryOptions::default();
        let read_bars = storage
            .read_bars("AAPL", Timeframe::Minute1, &options)
            .await
            .unwrap();
        assert_eq!(read_bars.len(), 3);
    }

    #[tokio::test]
    async fn test_write_and_read_ticks() {
        let storage = MemoryStorage::new();
        let ticks = vec![
            Tick::new(
                "AAPL".to_string(),
                "TEST".to_string(),
                Utc::now() - Duration::minutes(5),
                Price::from_f64(100.0),
                Volume::from_f64(100.0),
                crate::types::TradeDirection::Buy,
            ),
            Tick::new(
                "AAPL".to_string(),
                "TEST".to_string(),
                Utc::now(),
                Price::from_f64(101.0),
                Volume::from_f64(200.0),
                crate::types::TradeDirection::Sell,
            ),
        ];

        let written = storage.write_ticks(&ticks).await.unwrap();
        assert_eq!(written, 2);

        let options = QueryOptions::default();
        let read_ticks = storage.read_ticks("AAPL", &options).await.unwrap();
        assert_eq!(read_ticks.len(), 2);
    }

    #[tokio::test]
    async fn test_write_and_read_quotes() {
        let storage = MemoryStorage::new();
        let quotes = vec![
            Quote::new(
                "AAPL".to_string(),
                "TEST".to_string(),
                Utc::now() - Duration::minutes(5),
                Price::from_f64(99.0),
                Volume::from_f64(100.0),
                Price::from_f64(101.0),
                Volume::from_f64(100.0),
            ),
            Quote::new(
                "AAPL".to_string(),
                "TEST".to_string(),
                Utc::now(),
                Price::from_f64(99.5),
                Volume::from_f64(150.0),
                Price::from_f64(101.5),
                Volume::from_f64(150.0),
            ),
        ];

        let written = storage.write_quotes(&quotes).await.unwrap();
        assert_eq!(written, 2);

        let latest = storage.read_latest_quote("AAPL").await.unwrap();
        assert!(latest.is_some());
        assert_eq!(latest.unwrap().bid_price.to_f64(), 99.5);
    }
}
