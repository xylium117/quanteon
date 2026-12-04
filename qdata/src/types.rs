//! Unified market data types for all providers.

use crate::error::DataError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Unique identifier for a market data event.
pub type EventId = Uuid;

/// Price type with fixed precision to avoid floating point issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Price(pub i64);

impl Price {
    /// Scale factor for price precision (8 decimal places).
    pub const SCALE: i64 = 100_000_000;

    /// Create a new Price from a float value.
    pub fn from_f64(value: f64) -> Self {
        Self((value * Self::SCALE as f64).round() as i64)
    }

    /// Create a new Price from a scaled integer.
    pub const fn from_scaled(value: i64) -> Self {
        Self(value)
    }

    /// Convert to f64.
    pub fn to_f64(&self) -> f64 {
        self.0 as f64 / Self::SCALE as f64
    }

    /// Get the raw scaled value.
    pub const fn raw(&self) -> i64 {
        self.0
    }

    /// Check if price is zero.
    pub fn is_zero(&self) -> bool {
        self.0 == 0
    }

    /// Check if price is positive.
    pub fn is_positive(&self) -> bool {
        self.0 > 0
    }
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.8}", self.to_f64())
    }
}

impl From<f64> for Price {
    fn from(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl From<Price> for f64 {
    fn from(price: Price) -> Self {
        price.to_f64()
    }
}

/// Volume type with fixed precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Volume(pub i64);

impl Volume {
    /// Scale factor for volume precision (8 decimal places for crypto).
    pub const SCALE: i64 = 100_000_000;

    /// Create a new Volume from a float value.
    pub fn from_f64(value: f64) -> Self {
        Self((value * Self::SCALE as f64).round() as i64)
    }

    /// Create a new Volume from a scaled integer.
    pub const fn from_scaled(value: i64) -> Self {
        Self(value)
    }

    /// Convert to f64.
    pub fn to_f64(&self) -> f64 {
        self.0 as f64 / Self::SCALE as f64
    }

    /// Get the raw scaled value.
    pub const fn raw(&self) -> i64 {
        self.0
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.8}", self.to_f64())
    }
}

impl From<f64> for Volume {
    fn from(value: f64) -> Self {
        Self::from_f64(value)
    }
}

impl From<Volume> for f64 {
    fn from(vol: Volume) -> Self {
        vol.to_f64()
    }
}

/// Market data timeframe/interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Timeframe {
    /// Tick data (every trade/quote).
    Tick,
    /// 1 second.
    Second1,
    /// 5 seconds.
    Second5,
    /// 15 seconds.
    Second15,
    /// 30 seconds.
    Second30,
    /// 1 minute.
    Minute1,
    /// 2 minutes.
    Minute2,
    /// 3 minutes.
    Minute3,
    /// 5 minutes.
    Minute5,
    /// 10 minutes.
    Minute10,
    /// 15 minutes.
    Minute15,
    /// 30 minutes.
    Minute30,
    /// 1 hour.
    Hour1,
    /// 2 hours.
    Hour2,
    /// 4 hours.
    Hour4,
    /// 6 hours.
    Hour6,
    /// 8 hours.
    Hour8,
    /// 12 hours.
    Hour12,
    /// 1 day.
    Day1,
    /// 1 week.
    Week1,
    /// 1 month.
    Month1,
}

impl Timeframe {
    /// Get the duration in seconds.
    pub fn as_seconds(&self) -> Option<u64> {
        match self {
            Self::Tick => None,
            Self::Second1 => Some(1),
            Self::Second5 => Some(5),
            Self::Second15 => Some(15),
            Self::Second30 => Some(30),
            Self::Minute1 => Some(60),
            Self::Minute2 => Some(120),
            Self::Minute3 => Some(180),
            Self::Minute5 => Some(300),
            Self::Minute10 => Some(600),
            Self::Minute15 => Some(900),
            Self::Minute30 => Some(1800),
            Self::Hour1 => Some(3600),
            Self::Hour2 => Some(7200),
            Self::Hour4 => Some(14400),
            Self::Hour6 => Some(21600),
            Self::Hour8 => Some(28800),
            Self::Hour12 => Some(43200),
            Self::Day1 => Some(86400),
            Self::Week1 => Some(604800),
            Self::Month1 => Some(2592000), // Approximate
        }
    }

    /// Get the duration in milliseconds.
    pub fn as_millis(&self) -> Option<u64> {
        self.as_seconds().map(|s| s * 1000)
    }

    /// Check if this is an intraday timeframe.
    pub fn is_intraday(&self) -> bool {
        matches!(
            self,
            Self::Tick
                | Self::Second1
                | Self::Second5
                | Self::Second15
                | Self::Second30
                | Self::Minute1
                | Self::Minute2
                | Self::Minute3
                | Self::Minute5
                | Self::Minute10
                | Self::Minute15
                | Self::Minute30
                | Self::Hour1
                | Self::Hour2
                | Self::Hour4
                | Self::Hour6
                | Self::Hour8
                | Self::Hour12
        )
    }

    /// Get a human-readable name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Tick => "tick",
            Self::Second1 => "1s",
            Self::Second5 => "5s",
            Self::Second15 => "15s",
            Self::Second30 => "30s",
            Self::Minute1 => "1m",
            Self::Minute2 => "2m",
            Self::Minute3 => "3m",
            Self::Minute5 => "5m",
            Self::Minute10 => "10m",
            Self::Minute15 => "15m",
            Self::Minute30 => "30m",
            Self::Hour1 => "1h",
            Self::Hour2 => "2h",
            Self::Hour4 => "4h",
            Self::Hour6 => "6h",
            Self::Hour8 => "8h",
            Self::Hour12 => "12h",
            Self::Day1 => "1d",
            Self::Week1 => "1w",
            Self::Month1 => "1M",
        }
    }
}

impl fmt::Display for Timeframe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl std::str::FromStr for Timeframe {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "tick" | "t" => Ok(Self::Tick),
            "1s" | "s1" | "second" => Ok(Self::Second1),
            "5s" | "s5" => Ok(Self::Second5),
            "15s" | "s15" => Ok(Self::Second15),
            "30s" | "s30" => Ok(Self::Second30),
            "1m" | "m1" | "minute" => Ok(Self::Minute1),
            "2m" | "m2" => Ok(Self::Minute2),
            "3m" | "m3" => Ok(Self::Minute3),
            "5m" | "m5" => Ok(Self::Minute5),
            "10m" | "m10" => Ok(Self::Minute10),
            "15m" | "m15" => Ok(Self::Minute15),
            "30m" | "m30" => Ok(Self::Minute30),
            "1h" | "h1" | "hour" => Ok(Self::Hour1),
            "2h" | "h2" => Ok(Self::Hour2),
            "4h" | "h4" => Ok(Self::Hour4),
            "6h" | "h6" => Ok(Self::Hour6),
            "8h" | "h8" => Ok(Self::Hour8),
            "12h" | "h12" => Ok(Self::Hour12),
            "1d" | "d1" | "day" => Ok(Self::Day1),
            "1w" | "w1" | "week" => Ok(Self::Week1),
            "1mo" | "1mth" | "month" => Ok(Self::Month1),
            _ => Err(format!("Unknown timeframe: {}", s)),
        }
    }
}

/// Market data side (bid/ask).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Bid side.
    Bid,
    /// Ask side.
    Ask,
    /// Mid price (bid + ask) / 2.
    Mid,
    /// Trade side (buy/sell).
    Trade,
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bid => write!(f, "bid"),
            Self::Ask => write!(f, "ask"),
            Self::Mid => write!(f, "mid"),
            Self::Trade => write!(f, "trade"),
        }
    }
}

/// Trade direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TradeDirection {
    /// Buy trade.
    Buy,
    /// Sell trade.
    Sell,
    /// Unknown direction.
    Unknown,
}

impl fmt::Display for TradeDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Buy => write!(f, "buy"),
            Self::Sell => write!(f, "sell"),
            Self::Unknown => write!(f, "unknown"),
        }
    }
}

/// OHLCV bar (candlestick) data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bar {
    /// Unique event ID.
    pub id: EventId,
    /// Symbol/ticker.
    pub symbol: String,
    /// Exchange/venue.
    pub exchange: String,
    /// Timeframe of this bar.
    pub timeframe: Timeframe,
    /// Bar open timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Open price.
    pub open: Price,
    /// High price.
    pub high: Price,
    /// Low price.
    pub low: Price,
    /// Close price.
    pub close: Price,
    /// Volume.
    pub volume: Volume,
    /// Number of trades (optional).
    pub trade_count: Option<u64>,
    /// VWAP (optional).
    pub vwap: Option<Price>,
    /// Bid volume (optional).
    pub bid_volume: Option<Volume>,
    /// Ask volume (optional).
    pub ask_volume: Option<Volume>,
}

impl Bar {
    /// Create a new bar.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        symbol: String,
        exchange: String,
        timeframe: Timeframe,
        timestamp: DateTime<Utc>,
        open: Price,
        high: Price,
        low: Price,
        close: Price,
        volume: Volume,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            symbol,
            exchange,
            timeframe,
            timestamp,
            open,
            high,
            low,
            close,
            volume,
            trade_count: None,
            vwap: None,
            bid_volume: None,
            ask_volume: None,
        }
    }

    /// Create a new bar builder for ergonomic construction.
    pub fn builder() -> BarBuilder {
        BarBuilder::new()
    }
}

/// Builder for [`Bar`] to avoid too many arguments.
#[derive(Debug, Default, Clone)]
pub struct BarBuilder {
    symbol: Option<String>,
    exchange: Option<String>,
    timeframe: Option<Timeframe>,
    timestamp: Option<DateTime<Utc>>,
    open: Option<Price>,
    high: Option<Price>,
    low: Option<Price>,
    close: Option<Price>,
    volume: Option<Volume>,
    trade_count: Option<u64>,
    vwap: Option<Price>,
    bid_volume: Option<Volume>,
    ask_volume: Option<Volume>,
}

impl BarBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the symbol.
    pub fn symbol(mut self, symbol: String) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// Set the exchange.
    pub fn exchange(mut self, exchange: String) -> Self {
        self.exchange = Some(exchange);
        self
    }

    /// Set the timeframe.
    pub fn timeframe(mut self, timeframe: Timeframe) -> Self {
        self.timeframe = Some(timeframe);
        self
    }

    /// Set the timestamp.
    pub fn timestamp(mut self, timestamp: DateTime<Utc>) -> Self {
        self.timestamp = Some(timestamp);
        self
    }

    /// Set the open price.
    pub fn open(mut self, open: Price) -> Self {
        self.open = Some(open);
        self
    }

    /// Set the high price.
    pub fn high(mut self, high: Price) -> Self {
        self.high = Some(high);
        self
    }

    /// Set the low price.
    pub fn low(mut self, low: Price) -> Self {
        self.low = Some(low);
        self
    }

    /// Set the close price.
    pub fn close(mut self, close: Price) -> Self {
        self.close = Some(close);
        self
    }

    /// Set the volume.
    pub fn volume(mut self, volume: Volume) -> Self {
        self.volume = Some(volume);
        self
    }

    /// Set the trade count.
    pub fn trade_count(mut self, trade_count: u64) -> Self {
        self.trade_count = Some(trade_count);
        self
    }

    /// Set the VWAP.
    pub fn vwap(mut self, vwap: Price) -> Self {
        self.vwap = Some(vwap);
        self
    }

    /// Set the bid volume.
    pub fn bid_volume(mut self, bid_volume: Volume) -> Self {
        self.bid_volume = Some(bid_volume);
        self
    }

    /// Set the ask volume.
    pub fn ask_volume(mut self, ask_volume: Volume) -> Self {
        self.ask_volume = Some(ask_volume);
        self
    }

    /// Build the bar.
    pub fn build(self) -> Result<Bar, DataError> {
        let symbol = self.symbol.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "symbol is required".to_string(),
        })?;
        let exchange = self.exchange.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "exchange is required".to_string(),
        })?;
        let timeframe = self.timeframe.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "timeframe is required".to_string(),
        })?;
        let timestamp = self.timestamp.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "timestamp is required".to_string(),
        })?;
        let open = self.open.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "open is required".to_string(),
        })?;
        let high = self.high.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "high is required".to_string(),
        })?;
        let low = self.low.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "low is required".to_string(),
        })?;
        let close = self.close.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "close is required".to_string(),
        })?;
        let volume = self.volume.ok_or_else(|| DataError::InvalidSymbol {
            provider: "builder".to_string(),
            symbol: "unknown".to_string(),
            message: "volume is required".to_string(),
        })?;

        Ok(Bar {
            id: Uuid::new_v4(),
            symbol,
            exchange,
            timeframe,
            timestamp,
            open,
            high,
            low,
            close,
            volume,
            trade_count: self.trade_count,
            vwap: self.vwap,
            bid_volume: self.bid_volume,
            ask_volume: self.ask_volume,
        })
    }
}

impl Bar {
    /// Check if the bar is valid (OHLC consistency).
    pub fn is_valid(&self) -> bool {
        self.high >= self.open
            && self.high >= self.close
            && self.low <= self.open
            && self.low <= self.close
            && self.volume.0 >= 0
    }

    /// Get the typical price (HLC/3).
    pub fn typical_price(&self) -> Price {
        Price::from_scaled((self.high.0 + self.low.0 + self.close.0) / 3)
    }

    /// Get the bar range (high - low).
    pub fn range(&self) -> Price {
        Price::from_scaled(self.high.0 - self.low.0)
    }

    /// Get the body size (|close - open|).
    pub fn body_size(&self) -> Price {
        Price::from_scaled((self.close.0 - self.open.0).abs())
    }

    /// Check if the bar is bullish (close > open).
    pub fn is_bullish(&self) -> bool {
        self.close > self.open
    }

    /// Check if the bar is bearish (close < open).
    pub fn is_bearish(&self) -> bool {
        self.close < self.open
    }

    /// Check if the bar is a doji (open ≈ close).
    pub fn is_doji(&self, threshold: f64) -> bool {
        let body = self.body_size().to_f64();
        let range = self.range().to_f64();
        if range == 0.0 {
            return true;
        }
        body / range < threshold
    }
}

/// Individual trade/tick data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    /// Unique event ID.
    pub id: EventId,
    /// Symbol/ticker.
    pub symbol: String,
    /// Exchange/venue.
    pub exchange: String,
    /// Trade timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Trade price.
    pub price: Price,
    /// Trade volume.
    pub volume: Volume,
    /// Trade direction.
    pub direction: TradeDirection,
    /// Trade ID from exchange (optional).
    pub trade_id: Option<String>,
    /// Aggressor side (optional).
    pub aggressor: Option<Side>,
}

impl Tick {
    /// Create a new tick.
    pub fn new(
        symbol: String,
        exchange: String,
        timestamp: DateTime<Utc>,
        price: Price,
        volume: Volume,
        direction: TradeDirection,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            symbol,
            exchange,
            timestamp,
            price,
            volume,
            direction,
            trade_id: None,
            aggressor: None,
        }
    }
}

/// Order book level (price + volume).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderBookLevel {
    /// Price level.
    pub price: Price,
    /// Volume at this price level.
    pub volume: Volume,
    /// Number of orders at this level (optional).
    pub order_count: Option<u32>,
}

impl OrderBookLevel {
    /// Create a new order book level.
    pub fn new(price: Price, volume: Volume) -> Self {
        Self {
            price,
            volume,
            order_count: None,
        }
    }
}

/// Order book snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderBook {
    /// Unique event ID.
    pub id: EventId,
    /// Symbol/ticker.
    pub symbol: String,
    /// Exchange/venue.
    pub exchange: String,
    /// Snapshot timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Bid levels (sorted descending by price).
    pub bids: Vec<OrderBookLevel>,
    /// Ask levels (sorted ascending by price).
    pub asks: Vec<OrderBookLevel>,
    /// Sequence number (optional).
    pub sequence: Option<u64>,
}

impl OrderBook {
    /// Create a new order book.
    pub fn new(
        symbol: String,
        exchange: String,
        timestamp: DateTime<Utc>,
        bids: Vec<OrderBookLevel>,
        asks: Vec<OrderBookLevel>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            symbol,
            exchange,
            timestamp,
            bids,
            asks,
            sequence: None,
        }
    }

    /// Get best bid price.
    pub fn best_bid(&self) -> Option<Price> {
        self.bids.first().map(|l| l.price)
    }

    /// Get best ask price.
    pub fn best_ask(&self) -> Option<Price> {
        self.asks.first().map(|l| l.price)
    }

    /// Get mid price.
    pub fn mid_price(&self) -> Option<Price> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) => Some(Price::from_scaled((bid.0 + ask.0) / 2)),
            _ => None,
        }
    }

    /// Get spread.
    pub fn spread(&self) -> Option<Price> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) if ask.0 > bid.0 => Some(Price::from_scaled(ask.0 - bid.0)),
            _ => None,
        }
    }

    /// Get spread in basis points.
    pub fn spread_bps(&self) -> Option<f64> {
        match (self.best_bid(), self.best_ask()) {
            (Some(bid), Some(ask)) if bid.0 > 0 && ask.0 > bid.0 => {
                Some(((ask.0 - bid.0) as f64 / bid.0 as f64) * 10000.0)
            }
            _ => None,
        }
    }
}

/// Quote data (bid/ask).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    /// Unique event ID.
    pub id: EventId,
    /// Symbol/ticker.
    pub symbol: String,
    /// Exchange/venue.
    pub exchange: String,
    /// Quote timestamp (UTC).
    pub timestamp: DateTime<Utc>,
    /// Bid price.
    pub bid_price: Price,
    /// Bid volume.
    pub bid_volume: Volume,
    /// Ask price.
    pub ask_price: Price,
    /// Ask volume.
    pub ask_volume: Volume,
    /// Bid exchange (optional).
    pub bid_exchange: Option<String>,
    /// Ask exchange (optional).
    pub ask_exchange: Option<String>,
}

impl Quote {
    /// Create a new quote.
    pub fn new(
        symbol: String,
        exchange: String,
        timestamp: DateTime<Utc>,
        bid_price: Price,
        bid_volume: Volume,
        ask_price: Price,
        ask_volume: Volume,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            symbol,
            exchange,
            timestamp,
            bid_price,
            bid_volume,
            ask_price,
            ask_volume,
            bid_exchange: None,
            ask_exchange: None,
        }
    }

    /// Get mid price.
    pub fn mid_price(&self) -> Price {
        Price::from_scaled((self.bid_price.0 + self.ask_price.0) / 2)
    }

    /// Get spread.
    pub fn spread(&self) -> Price {
        Price::from_scaled(self.ask_price.0 - self.bid_price.0)
    }

    /// Get spread in basis points.
    pub fn spread_bps(&self) -> f64 {
        if self.bid_price.0 > 0 {
            ((self.ask_price.0 - self.bid_price.0) as f64 / self.bid_price.0 as f64) * 10000.0
        } else {
            0.0
        }
    }
}

/// Market data event enum for unified streaming.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum MarketEvent {
    /// Bar/candlestick event.
    Bar(Bar),
    /// Trade/tick event.
    Tick(Tick),
    /// Quote event.
    Quote(Quote),
    /// Order book event.
    OrderBook(OrderBook),
    /// Heartbeat/keepalive.
    Heartbeat {
        /// Provider name.
        provider: String,
        /// Timestamp.
        timestamp: DateTime<Utc>,
    },
    /// Error event.
    Error {
        /// Provider name.
        provider: String,
        /// Error message.
        message: String,
        /// Timestamp.
        timestamp: DateTime<Utc>,
    },
}

impl MarketEvent {
    /// Get the event timestamp.
    pub fn timestamp(&self) -> DateTime<Utc> {
        match self {
            Self::Bar(b) => b.timestamp,
            Self::Tick(t) => t.timestamp,
            Self::Quote(q) => q.timestamp,
            Self::OrderBook(ob) => ob.timestamp,
            Self::Heartbeat { timestamp, .. } => *timestamp,
            Self::Error { timestamp, .. } => *timestamp,
        }
    }

    /// Get the symbol.
    pub fn symbol(&self) -> Option<&str> {
        match self {
            Self::Bar(b) => Some(&b.symbol),
            Self::Tick(t) => Some(&t.symbol),
            Self::Quote(q) => Some(&q.symbol),
            Self::OrderBook(ob) => Some(&ob.symbol),
            _ => None,
        }
    }

    /// Get the provider/exchange.
    pub fn exchange(&self) -> Option<&str> {
        match self {
            Self::Bar(b) => Some(&b.exchange),
            Self::Tick(t) => Some(&t.exchange),
            Self::Quote(q) => Some(&q.exchange),
            Self::OrderBook(ob) => Some(&ob.exchange),
            Self::Heartbeat { provider, .. } => Some(provider),
            Self::Error { provider, .. } => Some(provider),
        }
    }
}

/// Symbol metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolInfo {
    /// Symbol/ticker.
    pub symbol: String,
    /// Exchange/venue.
    pub exchange: String,
    /// Full name/description.
    pub name: Option<String>,
    /// Asset class.
    pub asset_class: AssetClass,
    /// Base currency (for pairs).
    pub base_currency: Option<String>,
    /// Quote currency (for pairs).
    pub quote_currency: Option<String>,
    /// Minimum price increment (tick size).
    pub tick_size: Option<Price>,
    /// Minimum order size (lot size).
    pub lot_size: Option<Volume>,
    /// Maximum order size.
    pub max_order_size: Option<Volume>,
    /// Trading hours (optional).
    pub trading_hours: Option<String>,
    /// Whether the symbol is active.
    pub active: bool,
    /// Contract type (for derivatives).
    pub contract_type: Option<ContractType>,
    /// Expiration date (for derivatives).
    pub expiration: Option<DateTime<Utc>>,
    /// Strike price (for options).
    pub strike: Option<Price>,
    /// Option type (for options).
    pub option_type: Option<OptionType>,
    /// Underlying symbol (for derivatives).
    pub underlying: Option<String>,
}

/// Asset class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetClass {
    /// Equities/stocks.
    Equity,
    /// Exchange-traded funds.
    Etf,
    /// Foreign exchange.
    Forex,
    /// Cryptocurrency.
    Crypto,
    /// Futures.
    Futures,
    /// Options.
    Options,
    /// Bonds/fixed income.
    Bond,
    /// Commodities.
    Commodity,
    /// Index.
    Index,
    /// Mutual fund.
    MutualFund,
    /// Other/unknown.
    Other,
}

impl fmt::Display for AssetClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Equity => write!(f, "equity"),
            Self::Etf => write!(f, "etf"),
            Self::Forex => write!(f, "forex"),
            Self::Crypto => write!(f, "crypto"),
            Self::Futures => write!(f, "futures"),
            Self::Options => write!(f, "options"),
            Self::Bond => write!(f, "bond"),
            Self::Commodity => write!(f, "commodity"),
            Self::Index => write!(f, "index"),
            Self::MutualFund => write!(f, "mutual_fund"),
            Self::Other => write!(f, "other"),
        }
    }
}

/// Contract type for derivatives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractType {
    /// Perpetual futures.
    Perpetual,
    /// Fixed expiry futures.
    Futures,
    /// Call option.
    Call,
    /// Put option.
    Put,
    /// Forward contract.
    Forward,
    /// Swap.
    Swap,
}

/// Option type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionType {
    /// European option.
    European,
    /// American option.
    American,
    /// Bermudan option.
    Bermudan,
}

impl std::str::FromStr for ContractType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "perpetual" => Ok(ContractType::Perpetual),
            "futures" => Ok(ContractType::Futures),
            "call" => Ok(ContractType::Call),
            "put" => Ok(ContractType::Put),
            "forward" => Ok(ContractType::Forward),
            "swap" => Ok(ContractType::Swap),
            _ => Err(format!("Unknown ContractType: {}", s)),
        }
    }
}

impl std::str::FromStr for OptionType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "european" => Ok(OptionType::European),
            "american" => Ok(OptionType::American),
            "bermudan" => Ok(OptionType::Bermudan),
            _ => Err(format!("Unknown OptionType: {}", s)),
        }
    }
}

/// Pagination parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaginationParams {
    /// Maximum number of items per page.
    pub limit: u32,
    /// Page offset.
    pub offset: u32,
    /// Cursor for cursor-based pagination (optional).
    pub cursor: Option<String>,
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            limit: 1000,
            offset: 0,
            cursor: None,
        }
    }
}

impl PaginationParams {
    /// Create new pagination params with limit.
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            offset: 0,
            cursor: None,
        }
    }

    /// Set offset.
    pub fn with_offset(mut self, offset: u32) -> Self {
        self.offset = offset;
        self
    }

    /// Set cursor.
    pub fn with_cursor(mut self, cursor: String) -> Self {
        self.cursor = Some(cursor);
        self
    }
}

/// Time range for queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeRange {
    /// Start time (inclusive).
    pub start: DateTime<Utc>,
    /// End time (exclusive).
    pub end: DateTime<Utc>,
}

impl TimeRange {
    /// Create a new time range.
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Self, String> {
        if start >= end {
            return Err("Start time must be before end time".to_string());
        }
        Ok(Self { start, end })
    }

    /// Create a time range for the last N seconds.
    pub fn last_seconds(seconds: i64) -> Self {
        let end = Utc::now();
        let start = end - chrono::Duration::seconds(seconds);
        Self { start, end }
    }

    /// Create a time range for the last N minutes.
    pub fn last_minutes(minutes: i64) -> Self {
        let end = Utc::now();
        let start = end - chrono::Duration::minutes(minutes);
        Self { start, end }
    }

    /// Create a time range for the last N hours.
    pub fn last_hours(hours: i64) -> Self {
        let end = Utc::now();
        let start = end - chrono::Duration::hours(hours);
        Self { start, end }
    }

    /// Create a time range for the last N days.
    pub fn last_days(days: i64) -> Self {
        let end = Utc::now();
        let start = end - chrono::Duration::days(days);
        Self { start, end }
    }

    /// Get duration in seconds.
    pub fn duration_seconds(&self) -> i64 {
        (self.end - self.start).num_seconds()
    }

    /// Check if a timestamp is within the range.
    pub fn contains(&self, timestamp: DateTime<Utc>) -> bool {
        timestamp >= self.start && timestamp < self.end
    }
}

/// Data quality metrics.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DataQuality {
    /// Total records.
    pub total_records: u64,
    /// Valid records.
    pub valid_records: u64,
    /// Invalid records.
    pub invalid_records: u64,
    /// Missing records (gaps).
    pub missing_records: u64,
    /// Duplicate records.
    pub duplicate_records: u64,
    /// Out of order records.
    pub out_of_order_records: u64,
    /// First timestamp.
    pub first_timestamp: Option<DateTime<Utc>>,
    /// Last timestamp.
    pub last_timestamp: Option<DateTime<Utc>>,
    /// Quality score (0.0 - 1.0).
    pub quality_score: f64,
}

impl DataQuality {
    /// Calculate quality score.
    pub fn calculate_score(&mut self) {
        if self.total_records > 0 {
            self.quality_score = self.valid_records as f64 / self.total_records as f64;
        } else {
            self.quality_score = 1.0;
        }
    }

    /// Check if quality is acceptable.
    pub fn is_acceptable(&self, threshold: f64) -> bool {
        self.quality_score >= threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_price_conversion() {
        let price = Price::from_f64(123.456789);
        assert_eq!(price.raw(), 12345678900);
        assert!((price.to_f64() - 123.456789).abs() < 0.0000001);
    }

    #[test]
    fn test_volume_conversion() {
        let vol = Volume::from_f64(1000.5);
        assert_eq!(vol.raw(), 100050000000);
    }

    #[test]
    fn test_timeframe_parsing() {
        assert_eq!("1m".parse::<Timeframe>().unwrap(), Timeframe::Minute1);
        assert_eq!("1h".parse::<Timeframe>().unwrap(), Timeframe::Hour1);
        assert_eq!("1d".parse::<Timeframe>().unwrap(), Timeframe::Day1);
        assert_eq!("tick".parse::<Timeframe>().unwrap(), Timeframe::Tick);
    }

    #[test]
    fn test_bar_validation() {
        let bar = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            Utc::now(),
            Price::from_f64(100.0),
            Price::from_f64(105.0),
            Price::from_f64(95.0),
            Price::from_f64(102.0),
            Volume::from_f64(1000.0),
        );
        assert!(bar.is_valid());
        assert!(bar.is_bullish());
        assert!(!bar.is_bearish());
    }

    #[test]
    fn test_bar_invalid() {
        let bar = Bar::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Timeframe::Minute1,
            Utc::now(),
            Price::from_f64(100.0),
            Price::from_f64(95.0), // High < Open
            Price::from_f64(95.0),
            Price::from_f64(102.0),
            Volume::from_f64(1000.0),
        );
        assert!(!bar.is_valid());
    }

    #[test]
    fn test_quote_spread() {
        let quote = Quote::new(
            "AAPL".to_string(),
            "NASDAQ".to_string(),
            Utc::now(),
            Price::from_f64(100.0),
            Volume::from_f64(100.0),
            Price::from_f64(100.05),
            Volume::from_f64(100.0),
        );
        assert_eq!(quote.spread().to_f64(), 0.05);
        assert!((quote.spread_bps() - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_time_range() {
        let range = TimeRange::last_days(7);
        assert_eq!(range.duration_seconds(), 7 * 86400);
    }

    #[test]
    fn test_data_quality() {
        let mut quality = DataQuality {
            total_records: 100,
            valid_records: 95,
            invalid_records: 3,
            missing_records: 2,
            duplicate_records: 0,
            out_of_order_records: 0,
            first_timestamp: None,
            last_timestamp: None,
            quality_score: 0.0,
        };
        quality.calculate_score();
        assert!((quality.quality_score - 0.95).abs() < 0.001);
        assert!(quality.is_acceptable(0.9));
        assert!(!quality.is_acceptable(0.99));
    }
}
