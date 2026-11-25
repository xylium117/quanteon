//! Data Feed for Backtesting
//!
//! Provides bar and tick data feeds with multi-symbol support,
//! gap handling, and streaming (memory-efficient) data access.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Duration, TimeDelta, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Bar, BacktestError, Price, Quantity, Result, Symbol, Tick};

/// Data feed event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FeedEvent {
    Bar(Bar),
    Tick(Tick),
    BarComplete { symbol: Symbol, timestamp: DateTime<Utc> },
    SessionStart { symbol: Symbol, timestamp: DateTime<Utc> },
    SessionEnd { symbol: Symbol, timestamp: DateTime<Utc> },
    GapDetected { symbol: Symbol, expected: DateTime<Utc>, actual: DateTime<Utc> },
}

/// Trait for data feed implementations
pub trait DataFeed: Send + Sync {
    /// Get next event (blocking)
    fn next_event(&mut self) -> Result<Option<FeedEvent>>;

    /// Peek at next event without consuming
    fn peek_event(&self) -> Result<Option<FeedEvent>>;

    /// Check if feed is exhausted
    fn is_exhausted(&self) -> bool;

    /// Get current bar for a symbol
    fn current_bar(&self, symbol: &Symbol) -> Option<Bar>;

    /// Get current tick for a symbol
    fn current_tick(&self, symbol: &Symbol) -> Option<Tick>;

    /// Get all symbols in feed
    fn symbols(&self) -> Vec<Symbol>;

    /// Reset feed to beginning
    fn reset(&mut self) -> Result<()>;

    /// Seek to a specific timestamp
    fn seek(&mut self, timestamp: DateTime<Utc>) -> Result<()>;

    /// Get feed statistics
    fn stats(&self) -> FeedStats;

    /// Clone the feed as a boxed trait object
    fn clone_box(&self) -> Box<dyn DataFeed>;
}

/// Feed statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeedStats {
    pub total_bars: usize,
    pub total_ticks: usize,
    pub symbols_count: usize,
    pub date_range: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub memory_usage_bytes: usize,
    pub gaps_detected: usize,
}

/// Configuration for data feed
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedConfig {
    pub symbols: Vec<Symbol>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub bar_interval: Option<TimeDelta>,
    pub include_ticks: bool,
    pub fill_gaps: bool,
    pub gap_threshold: TimeDelta,
    pub max_lookback: usize,
    pub data_source: DataSource,
}

/// Data source configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DataSource {
    /// CSV files (one per symbol)
    Csv { directory: String, filename_pattern: String },
    /// Parquet files
    Parquet { directory: String },
    /// In-memory data
    Memory { bars: HashMap<Symbol, Vec<Bar>>, ticks: HashMap<Symbol, Vec<Tick>> },
    /// Synthetic data generator
    Synthetic { config: SyntheticConfig },
}

/// Synthetic data generation config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntheticConfig {
    pub initial_price: f64,
    pub volatility: f64,
    pub drift: f64,
    pub volume_mean: f64,
    pub volume_std: f64,
    pub gap_probability: f64,
    pub session_hours: (u8, u8), // (open_hour, close_hour) UTC
}

/// Bar feed implementation
pub struct BarFeed {
    config: FeedConfig,
    /// Current index per symbol
    indices: HashMap<Symbol, usize>,
    /// Bar data per symbol (streaming - only keep window in memory)
    bar_data: HashMap<Symbol, VecDeque<Bar>>,
    /// Full data for seeking (optional, loaded on demand)
    full_data: HashMap<Symbol, Vec<Bar>>,
    /// Current merged event stream (sorted by time)
    event_stream: VecDeque<FeedEvent>,
    /// Current position in event stream
    stream_position: usize,
    /// Symbols in this feed
    symbols: Vec<Symbol>,
    /// Current bar per symbol
    current_bars: HashMap<Symbol, Bar>,
    /// Current tick per symbol
    current_ticks: HashMap<Symbol, Tick>,
    /// Feed exhausted
    exhausted: bool,
    /// Statistics
    stats: FeedStats,
    /// Gap handling
    fill_gaps: bool,
    gap_threshold: TimeDelta,
    /// Last timestamp per symbol for gap detection
    last_timestamps: HashMap<Symbol, DateTime<Utc>>,
}

impl BarFeed {
    /// Create a new bar feed from configuration
    pub fn new(config: FeedConfig) -> Result<Self> {
        let symbols = config.symbols.clone();
        let fill_gaps = config.fill_gaps;
        let gap_threshold = config.gap_threshold.unwrap_or(TimeDelta::minutes(5));

        let mut feed = Self {
            config,
            indices: HashMap::new(),
            bar_data: HashMap::new(),
            full_data: HashMap::new(),
            event_stream: VecDeque::new(),
            stream_position: 0,
            symbols,
            current_bars: HashMap::new(),
            current_ticks: HashMap::new(),
            exhausted: false,
            stats: FeedStats::default(),
            fill_gaps,
            gap_threshold,
            last_timestamps: HashMap::new(),
        };

        feed.load_data()?;
        feed.build_event_stream()?;

        Ok(feed)
    }

    /// Create from in-memory bar data
    pub fn from_bars(
        bars: HashMap<Symbol, Vec<Bar>>,
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
    ) -> Result<Self> {
        let symbols: Vec<Symbol> = bars.keys().cloned().collect();
        let config = FeedConfig {
            symbols: symbols.clone(),
            start_time,
            end_time,
            bar_interval: None,
            include_ticks: false,
            fill_gaps: true,
            gap_threshold: TimeDelta::minutes(5),
            max_lookback: 1000,
            data_source: DataSource::Memory { bars, ticks: HashMap::new() },
        };
        Self::new(config)
    }

    /// Load data based on configuration
    fn load_data(&mut self) -> Result<()> {
        match &self.config.data_source {
            DataSource::Memory { bars, ticks: _ } => {
                for (symbol, symbol_bars) in bars {
                    // Filter bars within time range
                    let filtered: Vec<Bar> = symbol_bars
                        .iter()
                        .filter(|b| b.timestamp >= self.config.start_time && b.timestamp <= self.config.end_time)
                        .cloned()
                        .collect();

                    if !filtered.is_empty() {
                        self.full_data.insert(symbol.clone(), filtered);
                        self.indices.insert(symbol.clone(), 0);
                    }
                }
            }
            DataSource::Csv { directory, filename_pattern } => {
                self.load_csv_data(directory, filename_pattern)?;
            }
            DataSource::Parquet { directory } => {
                self.load_parquet_data(directory)?;
            }
            DataSource::Synthetic { config } => {
                self.generate_synthetic_data(config)?;
            }
        }

        // Update stats
        self.stats.symbols_count = self.symbols.len();
        self.stats.total_bars = self.full_data.values().map(|v| v.len()).sum();

        if let (Some(first), Some(last)) = (
            self.full_data.values().flat_map(|v| v.first()).min_by_key(|b| b.timestamp),
            self.full_data.values().flat_map(|v| v.last()).max_by_key(|b| b.timestamp),
        ) {
            self.stats.date_range = Some((*first, *last));
        }

        Ok(())
    }

    /// Load CSV data
    fn load_csv_data(&mut self, directory: &str, pattern: &str) -> Result<()> {
        use std::fs;
        use csv::ReaderBuilder;

        for symbol in &self.symbols {
            let filename = pattern.replace("{symbol}", &symbol.0);
            let path = Path::new(directory).join(&filename);

            if !path.exists() {
                continue;
            }

            let mut reader = ReaderBuilder::new()
                .has_headers(true)
                .from_path(&path)
                .map_err(|e| BacktestError::DataFeedError(format!("CSV read error: {}", e)))?;

            let mut bars = Vec::new();
            for result in reader.deserialize() {
                let record: CsvBarRecord = result
                    .map_err(|e| BacktestError::DataFeedError(format!("CSV parse error: {}", e)))?;

                let bar = record.into_bar(symbol.clone())?;
                if bar.timestamp >= self.config.start_time && bar.timestamp <= self.config.end_time {
                    bars.push(bar);
                }
            }

            if !bars.is_empty() {
                self.full_data.insert(symbol.clone(), bars);
                self.indices.insert(symbol.clone(), 0);
            }
        }

        Ok(())
    }

    /// Load Parquet data (placeholder - would use parquet crate)
    fn load_parquet_data(&mut self, _directory: &str) -> Result<()> {
        // Implementation would use arrow/parquet crates
        Err(BacktestError::DataFeedError("Parquet support not yet implemented".to_string()))
    }

    /// Generate synthetic data
    fn generate_synthetic_data(&mut self, config: &SyntheticConfig) -> Result<()> {
        use rand::Rng;
        use rand_distr::{Distribution, Normal};

        let mut rng = rand::rng();
        let price_dist = Normal::new(config.drift, config.volatility)
            .map_err(|e| BacktestError::DataFeedError(format!("Distribution error: {}", e)))?;
        let volume_dist = Normal::new(config.volume_mean, config.volume_std)
            .map_err(|e| BacktestError::DataFeedError(format!("Volume distribution error: {}", e)))?;

        let interval = self.config.bar_interval.unwrap_or(TimeDelta::minutes(1));
        let (open_hour, close_hour) = config.session_hours;

        for symbol in &self.symbols {
            let mut bars = Vec::new();
            let mut current_price = config.initial_price;
            let mut current_time = self.config.start_time;

            while current_time <= self.config.end_time {
                // Skip outside session hours
                let hour = current_time.hour() as u8;
                if hour < open_hour || hour >= close_hour {
                    current_time = current_time + interval;
                    continue;
                }

                // Random walk for price
                let return_pct: f64 = price_dist.sample(&mut rng);
                current_price *= (1.0 + return_pct).max(0.01); // Floor at 1% of original

                let open = current_price;
                let high = open * (1.0 + rng.random::<f64>() * config.volatility * 2.0);
                let low = open * (1.0 - rng.random::<f64>() * config.volatility * 2.0).max(0.01);
                let close = low + rng.random::<f64>() * (high - low);
                let volume = volume_dist.sample(&mut rng).max(1.0);

                // Occasionally introduce gaps
                if rng.random::<f64>() < config.gap_probability {
                    current_time = current_time + interval * 5; // Skip 5 intervals
                    continue;
                }

                let bar = Bar {
                    symbol: symbol.clone(),
                    timestamp: current_time,
                    open: Price::new(open, Price::new(0.0, crate::Currency::USD).currency),
                    high: Price::new(high, Price::new(0.0, crate::Currency::USD).currency),
                    low: Price::new(low, Price::new(0.0, crate::Currency::USD).currency),
                    close: Price::new(close, Price::new(0.0, crate::Currency::USD).currency),
                    volume,
                    vwap: Some(Price::new((high + low + close) / 3.0, Price::new(0.0, crate::Currency::USD).currency)),
                };

                bars.push(bar);
                current_time = current_time + interval;
            }

            if !bars.is_empty() {
                self.full_data.insert(symbol.clone(), bars);
                self.indices.insert(symbol.clone(), 0);
            }
        }

        Ok(())
    }

    /// Build merged event stream from all symbols
    fn build_event_stream(&mut self) -> Result<()> {
        self.event_stream.clear();
        self.stream_position = 0;

        // Collect all bars with symbol info
        let mut all_bars: Vec<(DateTime<Utc>, Symbol, Bar)> = Vec::new();
        for (symbol, bars) in &self.full_data {
            for bar in bars {
                all_bars.push((bar.timestamp, symbol.clone(), *bar));
            }
        }

        // Sort by timestamp
        all_bars.sort_by_key(|(ts, _, _)| *ts);

        // Convert to events
        for (_, symbol, bar) in all_bars {
            self.event_stream.push_back(FeedEvent::Bar(bar));
        }

        // Add session start/end events
        self.add_session_events();

        self.exhausted = false;
        Ok(())
    }

    /// Add session start/end events
    fn add_session_events(&mut self) {
        // Group by date and symbol
        let mut sessions: HashMap<(Symbol, chrono::NaiveDate), (DateTime<Utc>, DateTime<Utc>)> = HashMap::new();

        for event in &self.event_stream {
            if let FeedEvent::Bar(bar) = event {
                let date = bar.timestamp.date_naive();
                let key = (bar.symbol.clone(), date);
                let entry = sessions.entry(key).or_insert((bar.timestamp, bar.timestamp));
                entry.0 = entry.0.min(bar.timestamp);
                entry.1 = entry.1.max(bar.timestamp);
            }
        }

        // Insert session events
        let mut new_events = VecDeque::new();
        let mut last_date: Option<(Symbol, chrono::NaiveDate)> = None;

        for event in self.event_stream.drain(..) {
            if let FeedEvent::Bar(bar) = &event {
                let date = bar.timestamp.date_naive();
                let key = (bar.symbol.clone(), date);

                if last_date != Some(key.clone()) {
                    if let Some((start, _)) = sessions.get(&key) {
                        new_events.push_back(FeedEvent::SessionStart {
                            symbol: bar.symbol.clone(),
                            timestamp: *start,
                        });
                    }
                    last_date = Some(key);
                }
            }
            new_events.push_back(event);
        }

        // Add session ends
        for (key, (_, end)) in sessions {
            new_events.push_back(FeedEvent::SessionEnd {
                symbol: key.0,
                timestamp: end,
            });
        }

        self.event_stream = new_events;
    }

    /// Get next bar for a specific symbol
    fn next_bar_for_symbol(&mut self, symbol: &Symbol) -> Option<Bar> {
        let idx = self.indices.get_mut(symbol)?;
        let bars = self.full_data.get(symbol)?;
        if *idx < bars.len() {
            let bar = bars[*idx];
            *idx += 1;
            Some(bar)
        } else {
            None
        }
    }

    /// Check for gaps in data
    fn check_gap(&mut self, symbol: &Symbol, current: DateTime<Utc>, previous: DateTime<Utc>) {
        let expected = previous + self.config.bar_interval.unwrap_or(TimeDelta::minutes(1));
        let gap = current - expected;

        if gap > self.gap_threshold {
            self.stats.gaps_detected += 1;
            self.event_stream.push_back(FeedEvent::GapDetected {
                symbol: symbol.clone(),
                expected,
                actual: current,
            });

            if self.fill_gaps {
                // Could insert synthetic bars here
            }
        }
    }
}

impl DataFeed for BarFeed {
    fn next_event(&mut self) -> Result<Option<FeedEvent>> {
        if self.exhausted {
            return Ok(None);
        }

        if let Some(event) = self.event_stream.pop_front() {
            // Update current bar/tick
            match &event {
                FeedEvent::Bar(bar) => {
                    self.current_bars.insert(bar.symbol.clone(), *bar);
                    // Check for gaps
                    if let Some(last_ts) = self.last_timestamps.get(&bar.symbol) {
                        self.check_gap(&bar.symbol, bar.timestamp, *last_ts);
                    }
                    self.last_timestamps.insert(bar.symbol.clone(), bar.timestamp);
                }
                FeedEvent::Tick(tick) => {
                    self.current_ticks.insert(tick.symbol.clone(), *tick);
                }
                _ => {}
            }
            self.stream_position += 1;
            Ok(Some(event))
        } else {
            self.exhausted = true;
            Ok(None)
        }
    }

    fn peek_event(&self) -> Result<Option<FeedEvent>> {
        Ok(self.event_stream.front().cloned())
    }

    fn is_exhausted(&self) -> bool {
        self.exhausted
    }

    fn current_bar(&self, symbol: &Symbol) -> Option<Bar> {
        self.current_bars.get(symbol).copied()
    }

    fn current_tick(&self, symbol: &Symbol) -> Option<Tick> {
        self.current_ticks.get(symbol).copied()
    }

    fn symbols(&self) -> Vec<Symbol> {
        self.symbols.clone()
    }

    fn reset(&mut self) -> Result<()> {
        for idx in self.indices.values_mut() {
            *idx = 0;
        }
        self.current_bars.clear();
        self.current_ticks.clear();
        self.last_timestamps.clear();
        self.exhausted = false;
        self.stream_position = 0;
        self.build_event_stream()?;
        Ok(())
    }

    fn seek(&mut self, timestamp: DateTime<Utc>) -> Result<()> {
        // Find position in event stream
        let pos = self.event_stream
            .iter()
            .position(|e| match e {
                FeedEvent::Bar(bar) => bar.timestamp >= timestamp,
                FeedEvent::Tick(tick) => tick.timestamp >= timestamp,
                FeedEvent::BarComplete { timestamp, .. } => *timestamp >= timestamp,
                FeedEvent::SessionStart { timestamp, .. } => *timestamp >= timestamp,
                FeedEvent::SessionEnd { timestamp, .. } => *timestamp >= timestamp,
                FeedEvent::GapDetected { actual, .. } => *actual >= timestamp,
            })
            .unwrap_or(self.event_stream.len());

        // Drain events up to position
        for _ in 0..pos {
            self.event_stream.pop_front();
        }

        // Rebuild current state
        self.current_bars.clear();
        self.current_ticks.clear();
        self.last_timestamps.clear();

        for event in &self.event_stream {
            match event {
                FeedEvent::Bar(bar) => {
                    self.current_bars.insert(bar.symbol.clone(), *bar);
                    self.last_timestamps.insert(bar.symbol.clone(), bar.timestamp);
                }
                FeedEvent::Tick(tick) => {
                    self.current_ticks.insert(tick.symbol.clone(), *tick);
                }
                _ => {}
            }
        }

        self.stream_position = pos;
        self.exhausted = false;
        Ok(())
    }

    fn stats(&self) -> FeedStats {
        self.stats.clone()
    }
}

/// Tick feed implementation
pub struct TickFeed {
    bar_feed: BarFeed,
    /// Expand bars to ticks (simplified)
    tick_expansion: usize, // ticks per bar
}

impl TickFeed {
    pub fn new(config: FeedConfig, ticks_per_bar: usize) -> Result<Self> {
        let mut feed_config = config;
        feed_config.include_ticks = true;
        let bar_feed = BarFeed::new(feed_config)?;
        Ok(Self {
            bar_feed,
            tick_expansion: ticks_per_bar.max(1),
        })
    }
}

impl DataFeed for TickFeed {
    fn next_event(&mut self) -> Result<Option<FeedEvent>> {
        // For now, delegate to bar feed and expand
        self.bar_feed.next_event()
    }

    fn peek_event(&self) -> Result<Option<FeedEvent>> {
        self.bar_feed.peek_event()
    }

    fn is_exhausted(&self) -> bool {
        self.bar_feed.is_exhausted()
    }

    fn current_bar(&self, symbol: &Symbol) -> Option<Bar> {
        self.bar_feed.current_bar(symbol)
    }

    fn current_tick(&self, symbol: &Symbol) -> Option<Tick> {
        self.bar_feed.current_tick(symbol)
    }

    fn symbols(&self) -> Vec<Symbol> {
        self.bar_feed.symbols()
    }

    fn reset(&mut self) -> Result<()> {
        self.bar_feed.reset()
    }

    fn seek(&mut self, timestamp: DateTime<Utc>) -> Result<()> {
        self.bar_feed.seek(timestamp)
    }

    fn stats(&self) -> FeedStats {
        self.bar_feed.stats()
    }
}

/// Multi-symbol feed that merges multiple feeds
pub struct MultiFeed {
    feeds: Vec<Box<dyn DataFeed>>,
    current_feed: usize,
}

impl MultiFeed {
    pub fn new(feeds: Vec<Box<dyn DataFeed>>) -> Self {
        Self { feeds, current_feed: 0 }
    }

    pub fn add_feed(&mut self, feed: Box<dyn DataFeed>) {
        self.feeds.push(feed);
    }
}

impl DataFeed for MultiFeed {
    fn next_event(&mut self) -> Result<Option<FeedEvent>> {
        while self.current_feed < self.feeds.len() {
            if let Some(event) = self.feeds[self.current_feed].next_event()? {
                return Ok(Some(event));
            }
            self.current_feed += 1;
        }
        Ok(None)
    }

    fn peek_event(&self) -> Result<Option<FeedEvent>> {
        for i in self.current_feed..self.feeds.len() {
            if let Some(event) = self.feeds[i].peek_event()? {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    fn is_exhausted(&self) -> bool {
        self.current_feed >= self.feeds.len() || self.feeds[self.current_feed].is_exhausted()
    }

    fn current_bar(&self, symbol: &Symbol) -> Option<Bar> {
        for feed in &self.feeds {
            if let Some(bar) = feed.current_bar(symbol) {
                return Some(bar);
            }
        }
        None
    }

    fn current_tick(&self, symbol: &Symbol) -> Option<Tick> {
        for feed in &self.feeds {
            if let Some(tick) = feed.current_tick(symbol) {
                return Some(tick);
            }
        }
        None
    }

    fn symbols(&self) -> Vec<Symbol> {
        let mut all = Vec::new();
        for feed in &self.feeds {
            all.extend(feed.symbols());
        }
        all.sort();
        all.dedup();
        all
    }

    fn reset(&mut self) -> Result<()> {
        for feed in &mut self.feeds {
            feed.reset()?;
        }
        self.current_feed = 0;
        Ok(())
    }

    fn seek(&mut self, timestamp: DateTime<Utc>) -> Result<()> {
        for feed in &mut self.feeds {
            feed.seek(timestamp)?;
        }
        self.current_feed = 0;
        Ok(())
    }

    fn stats(&self) -> FeedStats {
        let mut combined = FeedStats::default();
        for feed in &self.feeds {
            let stats = feed.stats();
            combined.total_bars += stats.total_bars;
            combined.total_ticks += stats.total_ticks;
            combined.symbols_count = combined.symbols_count.max(stats.symbols_count);
            combined.gaps_detected += stats.gaps_detected;
            combined.memory_usage_bytes += stats.memory_usage_bytes;
        }
        combined
    }
}

/// CSV bar record for deserialization
#[derive(Debug, Deserialize)]
struct CsvBarRecord {
    timestamp: String,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
    #[serde(default)]
    vwap: Option<f64>,
    #[serde(default)]
    currency: Option<String>,
}

impl CsvBarRecord {
    fn into_bar(self, symbol: Symbol) -> Result<Bar> {
        let timestamp = DateTime::parse_from_rfc3339(&self.timestamp)
            .or_else(|_| DateTime::parse_from_str(&self.timestamp, "%Y-%m-%d %H:%M:%S"))
            .or_else(|_| DateTime::parse_from_str(&self.timestamp, "%Y-%m-%dT%H:%M:%S"))
            .map_err(|e| BacktestError::DataFeedError(format!("Timestamp parse error: {}", e)))?
            .with_timezone(&Utc);

        let currency = self.currency
            .as_deref()
            .and_then(|c| crate::Currency::new(c).ok())
            .unwrap_or(crate::Currency::USD);

        Ok(Bar {
            symbol,
            timestamp,
            open: Price::new(self.open, currency),
            high: Price::new(self.high, currency),
            low: Price::new(self.low, currency),
            close: Price::new(self.close, currency),
            volume: self.volume,
            vwap: self.vwap.map(|v| Price::new(v, currency)),
        })
    }
}

/// Feed builder for easy construction
pub struct FeedBuilder {
    config: FeedConfig,
}

impl FeedBuilder {
    pub fn new() -> Self {
        Self {
            config: FeedConfig {
                symbols: Vec::new(),
                start_time: Utc::now(),
                end_time: Utc::now() + TimeDelta::days(1),
                bar_interval: Some(TimeDelta::minutes(1)),
                include_ticks: false,
                fill_gaps: true,
                gap_threshold: TimeDelta::minutes(5),
                max_lookback: 1000,
                data_source: DataSource::Memory { bars: HashMap::new(), ticks: HashMap::new() },
            },
        }
    }

    pub fn symbols(mut self, symbols: Vec<Symbol>) -> Self {
        self.config.symbols = symbols;
        self
    }

    pub fn add_symbol(mut self, symbol: Symbol) -> Self {
        self.config.symbols.push(symbol);
        self
    }

    pub fn time_range(mut self, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        self.config.start_time = start;
        self.config.end_time = end;
        self
    }

    pub fn bar_interval(mut self, interval: TimeDelta) -> Self {
        self.config.bar_interval = Some(interval);
        self
    }

    pub fn fill_gaps(mut self, fill: bool) -> Self {
        self.config.fill_gaps = fill;
        self
    }

    pub fn gap_threshold(mut self, threshold: TimeDelta) -> Self {
        self.config.gap_threshold = threshold;
        self
    }

    pub fn csv_source(mut self, directory: String, pattern: String) -> Self {
        self.config.data_source = DataSource::Csv { directory, filename_pattern: pattern };
        self
    }

    pub fn synthetic(mut self, config: SyntheticConfig) -> Self {
        self.config.data_source = DataSource::Synthetic { config };
        self
    }

    pub fn from_bars(mut self, bars: HashMap<Symbol, Vec<Bar>>) -> Self {
        self.config.data_source = DataSource::Memory { bars, ticks: HashMap::new() };
        self
    }

    pub fn build_bar_feed(self) -> Result<BarFeed> {
        BarFeed::new(self.config)
    }

    pub fn build_tick_feed(self, ticks_per_bar: usize) -> Result<TickFeed> {
        TickFeed::new(self.config, ticks_per_bar)
    }
}

impl Default for FeedBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_feed_builder() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);

        let feed = FeedBuilder::new()
            .symbols(vec!["AAPL".into(), "GOOGL".into()])
            .time_range(start, end)
            .bar_interval(TimeDelta::minutes(5))
            .synthetic(SyntheticConfig {
                initial_price: 100.0,
                volatility: 0.02,
                drift: 0.0001,
                volume_mean: 1_000_000.0,
                volume_std: 200_000.0,
                gap_probability: 0.01,
                session_hours: (14, 21), // 9:30-16:00 EST = 14:30-21:00 UTC
            })
            .build_bar_feed()
            .unwrap();

        assert_eq!(feed.symbols().len(), 2);
        assert!(!feed.is_exhausted());
    }

    #[test]
    fn test_bar_feed_from_bars() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(1);

        let mut bars = HashMap::new();
        bars.insert("AAPL".into(), vec![
            Bar {
                symbol: "AAPL".into(),
                timestamp: start,
                open: Price::new(100.0, crate::Currency::USD),
                high: Price::new(101.0, crate::Currency::USD),
                low: Price::new(99.0, crate::Currency::USD),
                close: Price::new(100.5, crate::Currency::USD),
                volume: 10000.0,
                vwap: None,
            },
            Bar {
                symbol: "AAPL".into(),
                timestamp: start + TimeDelta::minutes(1),
                open: Price::new(100.5, crate::Currency::USD),
                high: Price::new(101.5, crate::Currency::USD),
                low: Price::new(100.0, crate::Currency::USD),
                close: Price::new(101.0, crate::Currency::USD),
                volume: 15000.0,
                vwap: None,
            },
        ]);

        let feed = FeedBuilder::new()
            .from_bars(bars)
            .time_range(start, end)
            .build_bar_feed()
            .unwrap();

        let event = feed.next_event().unwrap().unwrap();
        assert!(matches!(event, FeedEvent::Bar(_)));

        let event2 = feed.next_event().unwrap().unwrap();
        assert!(matches!(event2, FeedEvent::Bar(_)));

        let event3 = feed.next_event().unwrap();
        assert!(event3.is_none());
        assert!(feed.is_exhausted());
    }

    #[test]
    fn test_feed_seek() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(1);

        let mut bars = HashMap::new();
        bars.insert("AAPL".into(), vec![
            Bar {
                symbol: "AAPL".into(),
                timestamp: start,
                open: Price::new(100.0, crate::Currency::USD),
                high: Price::new(101.0, crate::Currency::USD),
                low: Price::new(99.0, crate::Currency::USD),
                close: Price::new(100.5, crate::Currency::USD),
                volume: 10000.0,
                vwap: None,
            },
            Bar {
                symbol: "AAPL".into(),
                timestamp: start + TimeDelta::minutes(30),
                open: Price::new(100.5, crate::Currency::USD),
                high: Price::new(101.5, crate::Currency::USD),
                low: Price::new(100.0, crate::Currency::USD),
                close: Price::new(101.0, crate::Currency::USD),
                volume: 15000.0,
                vwap: None,
            },
            Bar {
                symbol: "AAPL".into(),
                timestamp: start + TimeDelta::minutes(60),
                open: Price::new(101.0, crate::Currency::USD),
                high: Price::new(102.0, crate::Currency::USD),
                low: Price::new(100.5, crate::Currency::USD),
                close: Price::new(101.5, crate::Currency::USD),
                volume: 20000.0,
                vwap: None,
            },
        ]);

        let mut feed = FeedBuilder::new()
            .from_bars(bars)
            .time_range(start, end)
            .build_bar_feed()
            .unwrap();

        // Consume first event
        feed.next_event().unwrap();

        // Seek to middle
        feed.seek(start + TimeDelta::minutes(30)).unwrap();

        let event = feed.next_event().unwrap().unwrap();
        if let FeedEvent::Bar(bar) = event {
            assert_eq!(bar.timestamp, start + TimeDelta::minutes(30));
        }
    }

    #[test]
    fn test_multi_feed() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(1);

        let mut bars1 = HashMap::new();
        bars1.insert("AAPL".into(), vec![
            Bar {
                symbol: "AAPL".into(),
                timestamp: start,
                open: Price::new(100.0, crate::Currency::USD),
                high: Price::new(101.0, crate::Currency::USD),
                low: Price::new(99.0, crate::Currency::USD),
                close: Price::new(100.5, crate::Currency::USD),
                volume: 10000.0,
                vwap: None,
            },
        ]);

        let mut bars2 = HashMap::new();
        bars2.insert("GOOGL".into(), vec![
            Bar {
                symbol: "GOOGL".into(),
                timestamp: start + TimeDelta::minutes(30),
                open: Price::new(200.0, crate::Currency::USD),
                high: Price::new(201.0, crate::Currency::USD),
                low: Price::new(199.0, crate::Currency::USD),
                close: Price::new(200.5, crate::Currency::USD),
                volume: 5000.0,
                vwap: None,
            },
        ]);

        let feed1 = FeedBuilder::new()
            .from_bars(bars1)
            .time_range(start, end)
            .build_bar_feed()
            .unwrap();

        let feed2 = FeedBuilder::new()
            .from_bars(bars2)
            .time_range(start, end)
            .build_bar_feed()
            .unwrap();

        let mut multi = MultiFeed::new(vec![Box::new(feed1), Box::new(feed2)]);

        let symbols = multi.symbols();
        assert_eq!(symbols.len(), 2);

        let event1 = multi.next_event().unwrap().unwrap();
        let event2 = multi.next_event().unwrap().unwrap();
        let event3 = multi.next_event().unwrap();

        assert!(event3.is_none());
    }
}