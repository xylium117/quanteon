//! Data feed for market data replay

use crate::types::*;
use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use std::collections::{HashMap, VecDeque};

/// Trait for data feeds
pub trait DataFeed: Send + Sync {
    fn next_events(&mut self, time: DateTime<Utc>) -> Result<Vec<MarketEvent>, anyhow::Error>;
    fn has_more(&self) -> bool;
    fn reset(&mut self);
    fn symbols(&self) -> &[String];
    fn time_range(&self) -> (DateTime<Utc>, DateTime<Utc>);
}

/// Bar feed for OHLCV data
pub struct BarFeed {
    symbols: Vec<String>,
    data: HashMap<String, VecDeque<BarData>>,
    current_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
    frequency: DataFrequency,
    current_bars: HashMap<String, BarData>,
}

/// Internal bar data structure
#[derive(Debug, Clone)]
pub struct BarData {
    timestamp: DateTime<Utc>,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

impl BarFeed {
    pub fn new(
        symbols: Vec<String>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        frequency: DataFrequency,
    ) -> Self {
        // In production, this would load from qdata storage
        // For now, generate synthetic data
        let mut data = HashMap::new();

        for symbol in &symbols {
            let bars = Self::generate_synthetic_bars(symbol, start, end, frequency);
            data.insert(symbol.clone(), bars);
        }

        Self {
            symbols: symbols.clone(),
            data,
            current_time: start,
            end_time: end,
            frequency,
            current_bars: HashMap::new(),
        }
    }

    fn generate_synthetic_bars(
        _symbol: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        frequency: DataFrequency,
    ) -> VecDeque<BarData> {
        let mut rng = rand::rng();
        let mut bars = VecDeque::new();

        let step = match frequency {
            DataFrequency::Tick => Duration::seconds(1),
            DataFrequency::Second => Duration::seconds(1),
            DataFrequency::Minute => Duration::minutes(1),
            DataFrequency::Hour => Duration::hours(1),
            DataFrequency::Daily => Duration::days(1),
        };

        let mut price = 100.0 + rng.random::<f64>() * 50.0; // Random starting price 100-150
        let mut time = start;

        while time <= end {
            let volatility = 0.02; // 2% daily vol
            let drift = 0.0001; // Small positive drift

            let change = rng.random::<f64>() * volatility - volatility / 2.0 + drift;
            price *= 1.0 + change;
            price = price.max(0.01);

            let open = price * (1.0 + (rng.random::<f64>() - 0.5) * 0.005);
            let close = price * (1.0 + (rng.random::<f64>() - 0.5) * 0.005);
            let high = open.max(close) * (1.0 + rng.random::<f64>() * 0.01);
            let low = open.min(close) * (1.0 - rng.random::<f64>() * 0.01);
            let volume = (1000.0 + rng.random::<f64>() * 9000.0) as f64;

            bars.push_back(BarData {
                timestamp: time,
                open,
                high,
                low,
                close,
                volume,
            });

            time += step;
        }

        bars
    }

    pub fn from_data(symbols: Vec<String>, data: HashMap<String, Vec<BarData>>) -> Self {
        let mut deques = HashMap::new();
        let mut all_times = Vec::new();

        for (symbol, bars) in data {
            let deque: std::collections::VecDeque<BarData> = bars.into_iter().collect();
            if let Some(first) = deque.front() {
                all_times.push(first.timestamp);
            }
            if let Some(last) = deque.back() {
                all_times.push(last.timestamp);
            }
            deques.insert(symbol.clone(), deque);
        }

        let start = all_times.iter().min().copied().unwrap_or_else(Utc::now);
        let end = all_times.iter().max().copied().unwrap_or_else(Utc::now);

        Self {
            symbols,
            data: deques,
            current_time: start,
            end_time: end,
            frequency: DataFrequency::Daily,
            current_bars: HashMap::new(),
        }
    }
}

impl DataFeed for BarFeed {
    fn next_events(&mut self, time: DateTime<Utc>) -> Result<Vec<MarketEvent>, anyhow::Error> {
        let mut events = Vec::new();

        for symbol in &self.symbols {
            if let Some(queue) = self.data.get_mut(symbol) {
                // Advance to the bar for this time
                while let Some(bar) = queue.front() {
                    if bar.timestamp <= time {
                        let bar = queue.pop_front().unwrap();
                        self.current_bars.insert(symbol.clone(), bar.clone());

                        events.push(MarketEvent::Bar {
                            symbol: symbol.clone(),
                            timestamp: bar.timestamp,
                            open: bar.open,
                            high: bar.high,
                            low: bar.low,
                            close: bar.close,
                            volume: bar.volume,
                        });
                    } else {
                        break;
                    }
                }
            }
        }

        self.current_time = time;
        Ok(events)
    }

    fn has_more(&self) -> bool {
        self.current_time < self.end_time || self.data.values().any(|q| !q.is_empty())
    }

    fn reset(&mut self) {
        self.current_time = self
            .data
            .values()
            .filter_map(|q| q.front().map(|b| b.timestamp))
            .min()
            .unwrap_or_else(Utc::now);
        self.current_bars.clear();

        // Regenerate data (in real impl, would reload from storage)
        for symbol in &self.symbols {
            let bars = Self::generate_synthetic_bars(
                symbol,
                self.current_time,
                self.end_time,
                self.frequency,
            );
            self.data.insert(symbol.clone(), bars);
        }
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn time_range(&self) -> (DateTime<Utc>, DateTime<Utc>) {
        (self.current_time, self.end_time)
    }
}

/// Tick feed for trade/quote data
pub struct TickFeed {
    symbols: Vec<String>,
    trades: HashMap<String, VecDeque<TickData>>,
    quotes: HashMap<String, VecDeque<QuoteData>>,
    current_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct TickData {
    timestamp: DateTime<Utc>,
    price: f64,
    volume: f64,
    side: Option<Side>,
}

#[derive(Debug, Clone)]
struct QuoteData {
    timestamp: DateTime<Utc>,
    bid: f64,
    bid_size: f64,
    ask: f64,
    ask_size: f64,
}

impl TickFeed {
    pub fn new(symbols: Vec<String>, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        let mut trades = HashMap::new();
        let mut quotes = HashMap::new();

        for symbol in &symbols {
            trades.insert(
                symbol.clone(),
                Self::generate_synthetic_trades(symbol, start, end),
            );
            quotes.insert(
                symbol.clone(),
                Self::generate_synthetic_quotes(symbol, start, end),
            );
        }

        Self {
            symbols: symbols.clone(),
            trades,
            quotes,
            current_time: start,
            end_time: end,
        }
    }

    fn generate_synthetic_trades(
        _symbol: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> VecDeque<TickData> {
        let mut rng = rand::rng();
        let mut ticks = VecDeque::new();

        let mut price = 100.0 + rng.random::<f64>() * 50.0;
        let mut time = start;

        while time <= end {
            let n_ticks = rng.random_range(0..10);
            for _ in 0..n_ticks {
                let change = (rng.random::<f64>() - 0.5) * 0.001;
                price *= 1.0 + change;
                price = price.max(0.01);

                ticks.push_back(TickData {
                    timestamp: time,
                    price,
                    volume: rng.random::<f64>() * 1000.0,
                    side: if rng.random::<bool>() {
                        Some(Side::Buy)
                    } else {
                        Some(Side::Sell)
                    },
                });

                time += Duration::milliseconds(rng.random_range(10..1000));
            }
            time += Duration::seconds(1);
        }

        ticks
    }

    fn generate_synthetic_quotes(
        _symbol: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> VecDeque<QuoteData> {
        let mut rng = rand::rng();
        let mut quotes = VecDeque::new();

        let mut mid = 100.0 + rng.random::<f64>() * 50.0;
        let mut time = start;

        while time <= end {
            let spread = mid * 0.0005; // 5 bps spread
            let bid = mid - spread / 2.0;
            let ask = mid + spread / 2.0;

            quotes.push_back(QuoteData {
                timestamp: time,
                bid,
                bid_size: rng.random::<f64>() * 10000.0,
                ask,
                ask_size: rng.random::<f64>() * 10000.0,
            });

            let change = (rng.random::<f64>() - 0.5) * 0.001;
            mid *= 1.0 + change;
            mid = mid.max(0.01);
            time += Duration::milliseconds(100);
        }

        quotes
    }
}

impl DataFeed for TickFeed {
    fn next_events(&mut self, time: DateTime<Utc>) -> Result<Vec<MarketEvent>, anyhow::Error> {
        let mut events = Vec::new();

        for symbol in &self.symbols {
            // Process trades
            if let Some(queue) = self.trades.get_mut(symbol) {
                while let Some(tick) = queue.front() {
                    if tick.timestamp <= time {
                        let tick = queue.pop_front().unwrap();
                        events.push(MarketEvent::Tick {
                            symbol: symbol.clone(),
                            timestamp: tick.timestamp,
                            price: tick.price,
                            volume: tick.volume,
                            side: tick.side,
                        });
                    } else {
                        break;
                    }
                }
            }

            // Process quotes
            if let Some(queue) = self.quotes.get_mut(symbol) {
                while let Some(quote) = queue.front() {
                    if quote.timestamp <= time {
                        let quote = queue.pop_front().unwrap();
                        events.push(MarketEvent::Quote {
                            symbol: symbol.clone(),
                            timestamp: quote.timestamp,
                            bid: quote.bid,
                            bid_size: quote.bid_size,
                            ask: quote.ask,
                            ask_size: quote.ask_size,
                        });
                    } else {
                        break;
                    }
                }
            }
        }

        self.current_time = time;
        Ok(events)
    }

    fn has_more(&self) -> bool {
        self.current_time < self.end_time
            || self.trades.values().any(|q| !q.is_empty())
            || self.quotes.values().any(|q| !q.is_empty())
    }

    fn reset(&mut self) {
        self.current_time = self
            .trades
            .values()
            .filter_map(|q| q.front().map(|t| t.timestamp))
            .chain(
                self.quotes
                    .values()
                    .filter_map(|q| q.front().map(|t| t.timestamp)),
            )
            .min()
            .unwrap_or_else(Utc::now);

        for symbol in &self.symbols {
            self.trades.insert(
                symbol.clone(),
                Self::generate_synthetic_trades(symbol, self.current_time, self.end_time),
            );
            self.quotes.insert(
                symbol.clone(),
                Self::generate_synthetic_quotes(symbol, self.current_time, self.end_time),
            );
        }
    }

    fn symbols(&self) -> &[String] {
        &self.symbols
    }

    fn time_range(&self) -> (DateTime<Utc>, DateTime<Utc>) {
        (self.current_time, self.end_time)
    }
}

/// Multi-frequency feed combining bar and tick data
pub struct MultiFrequencyFeed {
    bar_feed: BarFeed,
    tick_feed: TickFeed,
    use_ticks: bool,
}

impl MultiFrequencyFeed {
    pub fn new(bar_feed: BarFeed, tick_feed: TickFeed) -> Self {
        Self {
            bar_feed,
            tick_feed,
            use_ticks: false,
        }
    }

    pub fn use_ticks(mut self, use_ticks: bool) -> Self {
        self.use_ticks = use_ticks;
        self
    }
}

impl DataFeed for MultiFrequencyFeed {
    fn next_events(&mut self, time: DateTime<Utc>) -> Result<Vec<MarketEvent>, anyhow::Error> {
        if self.use_ticks {
            self.tick_feed.next_events(time)
        } else {
            self.bar_feed.next_events(time)
        }
    }

    fn has_more(&self) -> bool {
        self.bar_feed.has_more() || self.tick_feed.has_more()
    }

    fn reset(&mut self) {
        self.bar_feed.reset();
        self.tick_feed.reset();
    }

    fn symbols(&self) -> &[String] {
        self.bar_feed.symbols()
    }

    fn time_range(&self) -> (DateTime<Utc>, DateTime<Utc>) {
        let (bar_start, bar_end) = self.bar_feed.time_range();
        let (tick_start, tick_end) = self.tick_feed.time_range();
        (bar_start.min(tick_start), bar_end.max(tick_end))
    }
}

/// Data feed builder
pub struct DataFeedBuilder {
    symbols: Vec<String>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    frequency: DataFrequency,
    use_ticks: bool,
}

impl DataFeedBuilder {
    pub fn new(symbols: Vec<String>, start: DateTime<Utc>, end: DateTime<Utc>) -> Self {
        Self {
            symbols,
            start,
            end,
            frequency: DataFrequency::Daily,
            use_ticks: false,
        }
    }

    pub fn frequency(mut self, freq: DataFrequency) -> Self {
        self.frequency = freq;
        self
    }

    pub fn use_ticks(mut self, use_ticks: bool) -> Self {
        self.use_ticks = use_ticks;
        self
    }

    pub fn build(self) -> Box<dyn DataFeed> {
        if self.use_ticks {
            let bar_feed = BarFeed::new(self.symbols.clone(), self.start, self.end, self.frequency);
            let tick_feed = TickFeed::new(self.symbols, self.start, self.end);
            Box::new(MultiFrequencyFeed::new(bar_feed, tick_feed).use_ticks(true))
        } else {
            Box::new(BarFeed::new(
                self.symbols,
                self.start,
                self.end,
                self.frequency,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn test_bar_feed() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 5, 0, 0, 0).unwrap();

        let mut feed = BarFeed::new(vec!["AAPL".to_string()], start, end, DataFrequency::Daily);

        let events = feed.next_events(start + chrono::Duration::days(1)).unwrap();
        assert!(!events.is_empty());

        match &events[0] {
            MarketEvent::Bar { symbol, close, .. } => {
                assert_eq!(symbol, "AAPL");
                assert!(*close > 0.0);
            }
            _ => panic!("Expected Bar event"),
        }
    }

    #[test]
    fn test_tick_feed() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 1, 0, 1, 0).unwrap();

        let mut feed = TickFeed::new(vec!["AAPL".to_string()], start, end);

        let events = feed
            .next_events(start + chrono::Duration::seconds(30))
            .unwrap();
        assert!(!events.is_empty());
    }
}
