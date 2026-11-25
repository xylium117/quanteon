//! Backtest Engine Core
//!
//! Event-driven backtest engine with execution models, portfolio management,
//! checkpointing, and deterministic replay capabilities.

pub mod clock;
pub mod data_feed;
pub mod engine;
pub mod parallel;
pub mod portfolio;
pub mod replay;
pub mod state;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use clock::VirtualClock;
pub use data_feed::{BarFeed, TickFeed, DataFeed, FeedEvent};
pub use engine::{BacktestEngine, BacktestConfig, BacktestResult};
pub use parallel::ParallelRunner;
pub use portfolio::{Portfolio, Position, MarginInfo, RiskCheckResult};
pub use replay::{EventStore, ReplayEngine, StoredEvent};
pub use state::{BacktestState, StateSnapshot, Checkpoint};

/// Unique identifier for a backtest run
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BacktestId(pub u64);

impl BacktestId {
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        Self(COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}

impl Default for BacktestId {
    fn default() -> Self {
        Self::new()
    }
}

/// Symbol identifier for trading instruments
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Symbol(pub String);

impl Symbol {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into().to_uppercase())
    }
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for Symbol {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for Symbol {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

/// Currency code (ISO 4217)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Currency(pub [u8; 3]);

impl Currency {
    pub const USD: Currency = Currency(*b"USD");
    pub const EUR: Currency = Currency(*b"EUR");
    pub const GBP: Currency = Currency(*b"GBP");
    pub const JPY: Currency = Currency(*b"JPY");
    pub const CHF: Currency = Currency(*b"CHF");
    pub const CAD: Currency = Currency(*b"CAD");
    pub const AUD: Currency = Currency(*b"AUD");

    pub fn new(code: &str) -> Result<Self, BacktestError> {
        if code.len() != 3 {
            return Err(BacktestError::InvalidCurrency(code.to_string()));
        }
        let mut arr = [0u8; 3];
        arr.copy_from_slice(code.to_uppercase().as_bytes());
        Ok(Self(arr))
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("XXX")
    }
}

impl std::fmt::Display for Currency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::str::FromStr for Currency {
    type Err = BacktestError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

/// Price with currency
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub amount: f64,
    pub currency: Currency,
}

impl Price {
    pub fn new(amount: f64, currency: Currency) -> Self {
        Self { amount, currency }
    }

    pub fn zero(currency: Currency) -> Self {
        Self { amount: 0.0, currency }
    }
}

/// Quantity of an asset
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantity(pub f64);

impl Quantity {
    pub fn new(qty: f64) -> Self {
        Self(qty)
    }
}

/// Exchange rate between two currencies
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FxRate {
    pub from: Currency,
    pub to: Currency,
    pub rate: f64,
    pub timestamp: DateTime<Utc>,
}

impl FxRate {
    pub fn convert(&self, amount: f64) -> f64 {
        amount * self.rate
    }

    pub fn inverse(&self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            rate: 1.0 / self.rate,
            timestamp: self.timestamp,
        }
    }
}

/// Order side
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderSide {
    Buy,
    Sell,
}

/// Order type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderType {
    Market,
    Limit,
    Stop,
    StopLimit,
}

/// Time in force
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeInForce {
    Day,
    GTC,      // Good Till Cancelled
    IOC,      // Immediate Or Cancel
    FOK,      // Fill Or Kill
}

/// Order representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: u64,
    pub symbol: Symbol,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub quantity: Quantity,
    pub price: Option<Price>,        // For limit/stop orders
    pub stop_price: Option<Price>,   // For stop orders
    pub time_in_force: TimeInForce,
    pub timestamp: DateTime<Utc>,
    pub strategy_id: Option<String>,
    pub metadata: serde_json::Value,
}

impl Order {
    pub fn new_market(symbol: Symbol, side: OrderSide, quantity: Quantity) -> Self {
        Self {
            id: 0, // Assigned by engine
            symbol,
            side,
            order_type: OrderType::Market,
            quantity,
            price: None,
            stop_price: None,
            time_in_force: TimeInForce::Day,
            timestamp: Utc::now(),
            strategy_id: None,
            metadata: serde_json::Value::Null,
        }
    }

    pub fn new_limit(symbol: Symbol, side: OrderSide, quantity: Quantity, price: Price) -> Self {
        Self {
            id: 0,
            symbol,
            side,
            order_type: OrderType::Limit,
            quantity,
            price: Some(price),
            stop_price: None,
            time_in_force: TimeInForce::Day,
            timestamp: Utc::now(),
            strategy_id: None,
            metadata: serde_json::Value::Null,
        }
    }
}

/// Fill representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub order_id: u64,
    pub symbol: Symbol,
    pub side: OrderSide,
    pub quantity: Quantity,
    pub price: Price,
    pub timestamp: DateTime<Utc>,
    pub commission: f64,
    pub slippage: f64,
}

/// Execution report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionReport {
    pub order_id: u64,
    pub status: OrderStatus,
    pub filled_quantity: Quantity,
    pub avg_fill_price: Option<Price>,
    pub remaining_quantity: Quantity,
    pub fills: Vec<Fill>,
    pub timestamp: DateTime<Utc>,
    pub error: Option<String>,
}

/// Order status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    New,
    PartiallyFilled,
    Filled,
    Cancelled,
    Rejected,
    Expired,
}

/// Strategy trait - implemented by user strategies
pub trait Strategy: Send + Sync {
    /// Called once at the start of the backtest
    fn on_start(&mut self, _context: &mut StrategyContext) {}

    /// Called on each bar/tick event
    fn on_event(&mut self, event: &FeedEvent, context: &mut StrategyContext);

    /// Called at the end of the backtest
    fn on_end(&mut self, _context: &mut StrategyContext, _result: &BacktestResult) {}
}

/// Context provided to strategy during backtest
pub struct StrategyContext {
    pub portfolio: Arc<parking_lot::RwLock<Portfolio>>,
    pub clock: Arc<VirtualClock>,
    pub data_feed: Arc<dyn DataFeed>,
    pub order_sender: crossbeam::channel::Sender<Order>,
    pub execution_receiver: crossbeam::channel::Receiver<ExecutionReport>,
    pub fx_rates: Arc<parking_lot::RwLock<FxRateTable>>,
    pub state: Arc<parking_lot::RwLock<BacktestState>>,
}

impl StrategyContext {
    /// Submit an order
    pub fn submit_order(&self, order: Order) -> Result<(), BacktestError> {
        self.order_sender.send(order).map_err(|_| BacktestError::ChannelClosed)
    }

    /// Get current portfolio (read-only)
    pub fn portfolio(&self) -> parking_lot::RwLockReadGuard<'_, Portfolio> {
        self.portfolio.read()
    }

    /// Get mutable portfolio access
    pub fn portfolio_mut(&self) -> parking_lot::RwLockWriteGuard<'_, Portfolio> {
        self.portfolio.write()
    }

    /// Get current time
    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// Get current bar for a symbol
    pub fn current_bar(&self, symbol: &Symbol) -> Option<Bar> {
        self.data_feed.current_bar(symbol)
    }

    /// Get FX rate
    pub fn fx_rate(&self, from: Currency, to: Currency) -> Option<FxRate> {
        self.fx_rates.read().get_rate(from, to)
    }
}

/// FX rate table for multi-currency support
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FxRateTable {
    rates: std::collections::HashMap<(Currency, Currency), FxRate>,
}

impl FxRateTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_rate(&mut self, rate: FxRate) {
        self.rates.insert((rate.from, rate.to), rate);
    }

    pub fn get_rate(&self, from: Currency, to: Currency) -> Option<FxRate> {
        if from == to {
            return Some(FxRate {
                from,
                to,
                rate: 1.0,
                timestamp: Utc::now(),
            });
        }
        self.rates.get(&(from, to)).cloned()
            .or_else(|| self.rates.get(&(to, from)).cloned().map(|r| r.inverse()))
    }

    pub fn convert(&self, amount: f64, from: Currency, to: Currency) -> Option<f64> {
        self.get_rate(from, to).map(|r| r.convert(amount))
    }
}

/// Bar data (OHLCV)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub symbol: Symbol,
    pub timestamp: DateTime<Utc>,
    pub open: Price,
    pub high: Price,
    pub low: Price,
    pub close: Price,
    pub volume: f64,
    pub vwap: Option<Price>,
}

impl Bar {
    pub fn typical_price(&self) -> Price {
        let tp = (self.high.amount + self.low.amount + self.close.amount) / 3.0;
        Price::new(tp, self.close.currency)
    }
}

/// Tick data
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tick {
    pub symbol: Symbol,
    pub timestamp: DateTime<Utc>,
    pub bid: Price,
    pub ask: Price,
    pub last: Option<Price>,
    pub volume: Option<f64>,
}

impl Tick {
    pub fn mid_price(&self) -> Price {
        let mid = (self.bid.amount + self.ask.amount) / 2.0;
        Price::new(mid, self.bid.currency)
    }

    pub fn spread(&self) -> f64 {
        self.ask.amount - self.bid.amount
    }
}

/// Backtest errors
#[derive(Debug, Error, Serialize, Deserialize)]
pub enum BacktestError {
    #[error("Invalid currency: {0}")]
    InvalidCurrency(String),

    #[error("Insufficient funds: required {required}, available {available}")]
    InsufficientFunds { required: f64, available: f64 },

    #[error("Insufficient margin: required {required}, available {available}")]
    InsufficientMargin { required: f64, available: f64 },

    #[error("Position not found: {0}")]
    PositionNotFound(String),

    #[error("Order not found: {0}")]
    OrderNotFound(u64),

    #[error("Invalid order: {0}")]
    InvalidOrder(String),

    #[error("Market closed for symbol: {0}")]
    MarketClosed(Symbol),

    #[error("Data feed error: {0}")]
    DataFeedError(String),

    #[error("Channel closed")]
    ChannelClosed,

    #[error("Checkpoint error: {0}")]
    CheckpointError(String),

    #[error("Replay error: {0}")]
    ReplayError(String),

    #[error("Serialization error: {0}")]
    SerializationError(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Strategy error: {0}")]
    StrategyError(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, BacktestError>;