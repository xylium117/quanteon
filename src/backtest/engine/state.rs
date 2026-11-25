//! State Management for Backtesting
//!
//! Provides serializable state for checkpoint/resume functionality,
//! snapshotting, and event sourcing.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::{BacktestError, BacktestId, Bar, BarFeed, ClockState, FeedEvent, FxRate, FxRateTable, Order, Portfolio, Position, Price, Result, Symbol, VirtualClock};

/// Complete backtest state for checkpointing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestState {
    pub backtest_id: BacktestId,
    pub config: BacktestConfigSnapshot,
    pub clock: ClockState,
    pub portfolio: PortfolioSnapshot,
    pub data_feed: DataFeedSnapshot,
    pub strategy_state: serde_json::Value,
    pub event_log: Vec<StoredEvent>,
    pub metrics: BacktestMetrics,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: u32,
}

/// Configuration snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfigSnapshot {
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub symbols: Vec<Symbol>,
    pub initial_capital: f64,
    pub base_currency: crate::Currency,
    pub max_leverage: f64,
    pub commission_per_share: f64,
    pub slippage_bps: f64,
    pub custom: serde_json::Value,
}

/// Portfolio snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioSnapshot {
    pub cash: HashMap<crate::Currency, f64>,
    pub positions: HashMap<Symbol, PositionSnapshot>,
    pub base_currency: crate::Currency,
    pub realized_pnl: f64,
    pub unrealized_pnl: f64,
    pub total_fees: f64,
    pub initial_capital: f64,
}

/// Position snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionSnapshot {
    pub symbol: Symbol,
    pub quantity: f64,
    pub avg_entry_price: Price,
    pub current_price: Price,
    pub unrealized_pnl: f64,
    pub realized_pnl: f64,
    pub margin_used: f64,
    pub last_update: DateTime<Utc>,
}

/// Data feed snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataFeedSnapshot {
    pub feed_type: String,
    pub current_indices: HashMap<Symbol, usize>,
    pub stream_position: usize,
    pub exhausted: bool,
    pub last_timestamps: HashMap<Symbol, DateTime<Utc>>,
}

/// Backtest metrics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BacktestMetrics {
    pub total_trades: u64,
    pub winning_trades: u64,
    pub losing_trades: u64,
    pub total_volume: f64,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub max_drawdown: f64,
    pub max_drawdown_pct: f64,
    pub peak_equity: f64,
    pub current_equity: f64,
    pub sharpe_ratio: Option<f64>,
    pub sortino_ratio: Option<f64>,
    pub calmar_ratio: Option<f64>,
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub profit_factor: f64,
}

/// Stored event for event sourcing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredEvent {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub event_type: EventType,
    pub payload: serde_json::Value,
    pub metadata: EventMetadata,
}

/// Event type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    BacktestStarted,
    BacktestCompleted,
    BacktestPaused,
    BacktestResumed,
    BarReceived,
    TickReceived,
    OrderSubmitted,
    OrderFilled,
    OrderCancelled,
    OrderRejected,
    PositionOpened,
    PositionClosed,
    PositionUpdated,
    MarginCall,
    RiskViolation,
    CheckpointCreated,
    CheckpointRestored,
    Custom(u32),
}

/// Event metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventMetadata {
    pub strategy_id: Option<String>,
    pub correlation_id: Option<Uuid>,
    pub causation_id: Option<Uuid>,
    pub tags: Vec<String>,
}

/// State snapshot for quick restore
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub backtest_id: BacktestId,
    pub timestamp: DateTime<Utc>,
    pub portfolio_value: f64,
    pub equity: f64,
    pub cash: f64,
    pub positions_count: usize,
    pub open_orders_count: usize,
    pub events_processed: u64,
}

/// Checkpoint information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: Uuid,
    pub backtest_id: BacktestId,
    pub timestamp: DateTime<Utc>,
    pub sequence: u64,
    pub state: BacktestState,
    pub metadata: CheckpointMetadata,
}

/// Checkpoint metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckpointMetadata {
    pub trigger: CheckpointTrigger,
    pub size_bytes: usize,
    pub compression: Option<String>,
    pub description: String,
}

/// Checkpoint trigger reason
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckpointTrigger {
    Manual,
    Scheduled,
    EventBased,
    ErrorRecovery,
    Shutdown,
}

/// State manager for checkpointing
pub struct StateManager {
    state: RwLock<Option<BacktestState>>,
    checkpoints: RwLock<Vec<Checkpoint>>,
    event_store: Arc<RwLock<EventStore>>,
    config: StateManagerConfig,
}

/// State manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateManagerConfig {
    pub checkpoint_interval: u64,      // Events between checkpoints
    pub max_checkpoints: usize,        // Max checkpoints to keep
    pub snapshot_interval: u64,        // Events between snapshots
    pub persist_path: Option<String>,  // Path for persistence
    pub compression: bool,             // Enable compression
    pub auto_save: bool,               // Auto-save on events
}

impl Default for StateManagerConfig {
    fn default() -> Self {
        Self {
            checkpoint_interval: 1000,
            max_checkpoints: 10,
            snapshot_interval: 100,
            persist_path: None,
            compression: true,
            auto_save: true,
        }
    }
}

/// Event store for event sourcing
pub struct EventStore {
    events: Vec<StoredEvent>,
    index: HashMap<EventType, Vec<usize>>,
    max_events: usize,
}

impl EventStore {
    pub fn new(max_events: usize) -> Self {
        Self {
            events: Vec::with_capacity(max_events),
            index: HashMap::new(),
            max_events,
        }
    }

    pub fn append(&mut self, event: StoredEvent) {
        let event_type = event.event_type;
        let index = self.events.len();

        self.events.push(event);

        // Maintain index
        self.index.entry(event_type).or_default().push(index);

        // Trim if needed
        if self.events.len() > self.max_events {
            let remove_count = self.events.len() - self.max_events;
            self.events.drain(0..remove_count);
            // Rebuild index (simplified)
            self.rebuild_index();
        }
    }

    fn rebuild_index(&mut self) {
        self.index.clear();
        for (i, event) in self.events.iter().enumerate() {
            self.index.entry(event.event_type).or_default().push(i);
        }
    }

    pub fn get_events(&self, event_type: Option<EventType>, limit: Option<usize>) -> Vec<&StoredEvent> {
        let events: Vec<_> = match event_type {
            Some(t) => self.index.get(&t).map(|idx| idx.iter().map(|&i| &self.events[i]).collect()).unwrap_or_default(),
            None => self.events.iter().collect(),
        };

        match limit {
            Some(l) => events.into_iter().rev().take(l).rev().collect(),
            None => events,
        }
    }

    pub fn get_events_since(&self, since: DateTime<Utc>, event_type: Option<EventType>) -> Vec<&StoredEvent> {
        self.get_events(event_type, None)
            .into_iter()
            .filter(|e| e.timestamp >= since)
            .collect()
    }

    pub fn count(&self) -> usize {
        self.events.len()
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.index.clear();
    }
}

impl StateManager {
    pub fn new(config: StateManagerConfig) -> Self {
        Self {
            state: RwLock::new(None),
            checkpoints: RwLock::new(Vec::new()),
            event_store: Arc::new(RwLock::new(EventStore::new(100_000))),
            config,
        }
    }

    pub fn initialize(&self, backtest_id: BacktestId, config: BacktestConfigSnapshot, portfolio: Portfolio) -> Result<()> {
        let clock_state = ClockState {
            current_time: config.start_time,
            start_time: config.start_time,
            end_time: config.end_time,
            speed: 1.0,
            running: false,
            paused: false,
            step_mode: false,
            scheduled_events: Vec::new(),
            next_event_id: 1,
        };

        let portfolio_snapshot = Self::portfolio_to_snapshot(&portfolio);
        let data_feed_snapshot = DataFeedSnapshot {
            feed_type: "BarFeed".to_string(),
            current_indices: HashMap::new(),
            stream_position: 0,
            exhausted: false,
            last_timestamps: HashMap::new(),
        };

        let state = BacktestState {
            backtest_id,
            config,
            clock: clock_state,
            portfolio: portfolio_snapshot,
            data_feed: data_feed_snapshot,
            strategy_state: serde_json::Value::Null,
            event_log: Vec::new(),
            metrics: BacktestMetrics::default(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            version: 1,
        };

        *self.state.write() = Some(state);
        Ok(())
    }

    fn portfolio_to_snapshot(portfolio: &Portfolio) -> PortfolioSnapshot {
        let mut positions = HashMap::new();
        for (symbol, pos) in portfolio.positions() {
            positions.insert(symbol.clone(), PositionSnapshot {
                symbol: pos.symbol.clone(),
                quantity: pos.quantity.0,
                avg_entry_price: pos.avg_entry_price,
                current_price: pos.current_price,
                unrealized_pnl: pos.unrealized_pnl,
                realized_pnl: pos.realized_pnl,
                margin_used: pos.margin_used,
                last_update: pos.last_update,
            });
        }

        PortfolioSnapshot {
            cash: portfolio.all_cash().clone(),
            positions,
            base_currency: portfolio.base_currency(),
            realized_pnl: portfolio.realized_pnl(),
            unrealized_pnl: portfolio.unrealized_pnl(),
            total_fees: portfolio.total_fees(),
            initial_capital: portfolio.initial_capital(),
        }
    }

    pub fn update_state<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut BacktestState),
    {
        let mut state_guard = self.state.write();
        if let Some(state) = state_guard.as_mut() {
            f(state);
            state.updated_at = Utc::now();
            state.version += 1;
        }
        Ok(())
    }

    pub fn get_state(&self) -> Option<BacktestState> {
        self.state.read().clone()
    }

    pub fn record_event(&self, event_type: EventType, payload: serde_json::Value, metadata: EventMetadata) {
        let event = StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type,
            payload,
            metadata,
        };

        self.event_store.write().append(event);

        // Auto-checkpoint
        if self.config.auto_save {
            let event_count = self.event_store.read().count();
            if event_count % self.config.checkpoint_interval == 0 {
                self.create_checkpoint(CheckpointTrigger::Scheduled, "Auto checkpoint".to_string()).ok();
            }
        }
    }

    pub fn create_checkpoint(&self, trigger: CheckpointTrigger, description: String) -> Result<Checkpoint> {
        let state = self.state.read().clone().ok_or(BacktestError::CheckpointError("No state to checkpoint".to_string()))?;

        let checkpoint = Checkpoint {
            id: Uuid::new_v4(),
            backtest_id: state.backtest_id,
            timestamp: Utc::now(),
            sequence: self.checkpoints.read().len() as u64 + 1,
            state: state.clone(),
            metadata: CheckpointMetadata {
                trigger,
                size_bytes: 0, // Would calculate actual size
                compression: if self.config.compression { Some("zstd".to_string()) } else { None },
                description,
            },
        };

        let mut checkpoints = self.checkpoints.write();
        checkpoints.push(checkpoint.clone());

        // Trim old checkpoints
        if checkpoints.len() > self.config.max_checkpoints {
            checkpoints.drain(0..checkpoints.len() - self.config.max_checkpoints);
        }

        // Persist if configured
        if let Some(path) = &self.config.persist_path {
            self.persist_checkpoint(&checkpoint, path)?;
        }

        Ok(checkpoint)
    }

    fn persist_checkpoint(&self, checkpoint: &Checkpoint, base_path: &str) -> Result<()> {
        let filename = format!("checkpoint_{}_{}.json", checkpoint.backtest_id.0, checkpoint.sequence);
        let path = Path::new(base_path).join(filename);

        let data = if self.config.compression {
            // Would use zstd compression
            serde_json::to_vec(checkpoint).map_err(|e| BacktestError::SerializationError(e.to_string()))?
        } else {
            serde_json::to_vec_pretty(checkpoint).map_err(|e| BacktestError::SerializationError(e.to_string()))?
        };

        std::fs::write(&path, data).map_err(|e| BacktestError::CheckpointError(e.to_string()))?;
        Ok(())
    }

    pub fn load_checkpoint(&self, checkpoint_id: Uuid) -> Result<BacktestState> {
        let checkpoints = self.checkpoints.read();
        let checkpoint = checkpoints.iter()
            .find(|c| c.id == checkpoint_id)
            .ok_or(BacktestError::CheckpointError("Checkpoint not found".to_string()))?;

        Ok(checkpoint.state.clone())
    }

    pub fn list_checkpoints(&self) -> Vec<Checkpoint> {
        self.checkpoints.read().clone()
    }

    pub fn restore_from_checkpoint(&self, checkpoint_id: Uuid) -> Result<()> {
        let state = self.load_checkpoint(checkpoint_id)?;
        *self.state.write() = Some(state);
        Ok(())
    }

    pub fn create_snapshot(&self) -> StateSnapshot {
        let state = self.state.read().clone().unwrap_or_else(|| BacktestState {
            backtest_id: BacktestId(0),
            config: BacktestConfigSnapshot {
                start_time: Utc::now(),
                end_time: Utc::now(),
                symbols: Vec::new(),
                initial_capital: 0.0,
                base_currency: crate::Currency::USD,
                max_leverage: 1.0,
                commission_per_share: 0.0,
                slippage_bps: 0.0,
                custom: serde_json::Value::Null,
            },
            clock: ClockState {
                current_time: Utc::now(),
                start_time: Utc::now(),
                end_time: Utc::now(),
                speed: 1.0,
                running: false,
                paused: false,
                step_mode: false,
                scheduled_events: Vec::new(),
                next_event_id: 1,
            },
            portfolio: PortfolioSnapshot {
                cash: HashMap::new(),
                positions: HashMap::new(),
                base_currency: crate::Currency::USD,
                realized_pnl: 0.0,
                unrealized_pnl: 0.0,
                total_fees: 0.0,
                initial_capital: 0.0,
            },
            data_feed: DataFeedSnapshot {
                feed_type: String::new(),
                current_indices: HashMap::new(),
                stream_position: 0,
                exhausted: false,
                last_timestamps: HashMap::new(),
            },
            strategy_state: serde_json::Value::Null,
            event_log: Vec::new(),
            metrics: BacktestMetrics::default(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            version: 0,
        });

        StateSnapshot {
            backtest_id: state.backtest_id,
            timestamp: Utc::now(),
            portfolio_value: state.portfolio.cash.values().sum::<f64>() + state.portfolio.positions.values().map(|p| p.current_price.amount * p.quantity).sum::<f64>(),
            equity: state.portfolio.realized_pnl + state.portfolio.unrealized_pnl + state.portfolio.initial_capital,
            cash: state.portfolio.cash.values().sum(),
            positions_count: state.portfolio.positions.len(),
            open_orders_count: 0, // Would track separately
            events_processed: state.event_log.len() as u64,
        }
    }

    pub fn get_event_store(&self) -> Arc<RwLock<EventStore>> {
        self.event_store.clone()
    }
}

/// Serialization utilities
pub mod serialization {
    use super::*;
    use bincode;
    use rmp_serde;

    pub fn to_json<T: Serialize>(value: &T) -> Result<String> {
        serde_json::to_string(value).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn to_json_pretty<T: Serialize>(value: &T) -> Result<String> {
        serde_json::to_string_pretty(value).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn from_json<T: for<'de> Deserialize<'de>>(json: &str) -> Result<T> {
        serde_json::from_str(json).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn to_binary<T: Serialize>(value: &T) -> Result<Vec<u8>> {
        bincode::serialize(value).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn from_binary<T: for<'de> Deserialize<'de>>(data: &[u8]) -> Result<T> {
        bincode::deserialize(data).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn to_msgpack<T: Serialize>(value: &T) -> Result<Vec<u8>> {
        rmp_serde::to_vec(value).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }

    pub fn from_msgpack<T: for<'de> Deserialize<'de>>(data: &[u8]) -> Result<T> {
        rmp_serde::from_slice(data).map_err(|e| BacktestError::SerializationError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_state_manager() {
        let config = StateManagerConfig::default();
        let manager = StateManager::new(config);

        let backtest_id = BacktestId(1);
        let backtest_config = BacktestConfigSnapshot {
            start_time: Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap(),
            end_time: Utc.with_ymd_and_hms(2024, 1, 1, 16, 0, 0).unwrap(),
            symbols: vec!["AAPL".into()],
            initial_capital: 100_000.0,
            base_currency: crate::Currency::USD,
            max_leverage: 2.0,
            commission_per_share: 0.01,
            slippage_bps: 1.0,
            custom: serde_json::Value::Null,
        };

        let portfolio = Portfolio::simple(100_000.0, crate::Currency::USD);
        manager.initialize(backtest_id, backtest_config, portfolio).unwrap();

        let state = manager.get_state().unwrap();
        assert_eq!(state.backtest_id, backtest_id);
        assert_eq!(state.config.initial_capital, 100_000.0);
    }

    #[test]
    fn test_checkpoint() {
        let config = StateManagerConfig {
            max_checkpoints: 3,
            ..Default::default()
        };
        let manager = StateManager::new(config);

        let backtest_id = BacktestId(1);
        let backtest_config = BacktestConfigSnapshot {
            start_time: Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap(),
            end_time: Utc.with_ymd_and_hms(2024, 1, 1, 16, 0, 0).unwrap(),
            symbols: vec!["AAPL".into()],
            initial_capital: 100_000.0,
            base_currency: crate::Currency::USD,
            max_leverage: 2.0,
            commission_per_share: 0.01,
            slippage_bps: 1.0,
            custom: serde_json::Value::Null,
        };

        let portfolio = Portfolio::simple(100_000.0, crate::Currency::USD);
        manager.initialize(backtest_id, backtest_config, portfolio).unwrap();

        // Create checkpoints
        for i in 0..5 {
            manager.create_checkpoint(CheckpointTrigger::Manual, format!("Checkpoint {}", i)).unwrap();
        }

        let checkpoints = manager.list_checkpoints();
        // Should only keep max_checkpoints (3)
        assert_eq!(checkpoints.len(), 3);
        assert_eq!(checkpoints[0].metadata.description, "Checkpoint 2");
        assert_eq!(checkpoints[2].metadata.description, "Checkpoint 4");
    }

    #[test]
    fn test_event_store() {
        let mut store = EventStore::new(1000);

        store.append(StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: EventType::OrderSubmitted,
            payload: serde_json::json!({"symbol": "AAPL"}),
            metadata: EventMetadata::default(),
        });

        store.append(StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: EventType::OrderFilled,
            payload: serde_json::json!({"symbol": "AAPL", "price": 150.0}),
            metadata: EventMetadata::default(),
        });

        let events = store.get_events(Some(EventType::OrderFilled), None);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, EventType::OrderFilled);
    }

    #[test]
    fn test_serialization() {
        let snapshot = StateSnapshot {
            backtest_id: BacktestId(1),
            timestamp: Utc::now(),
            portfolio_value: 100_000.0,
            equity: 101_000.0,
            cash: 50_000.0,
            positions_count: 2,
            open_orders_count: 1,
            events_processed: 100,
        };

        let json = serialization::to_json(&snapshot).unwrap();
        let deserialized: StateSnapshot = serialization::from_json(&json).unwrap();
        assert_eq!(deserialized.backtest_id, snapshot.backtest_id);
        assert_eq!(deserialized.portfolio_value, snapshot.portfolio_value);

        let binary = serialization::to_binary(&snapshot).unwrap();
        let deserialized2: StateSnapshot = serialization::from_binary(&binary).unwrap();
        assert_eq!(deserialized2.backtest_id, snapshot.backtest_id);
    }

    #[test]
    fn test_portfolio_snapshot() {
        let mut portfolio = Portfolio::simple(100_000.0, crate::Currency::USD);
        let symbol = Symbol::new("AAPL");

        let fill = crate::Fill {
            order_id: 1,
            symbol: symbol.clone(),
            side: crate::OrderSide::Buy,
            quantity: crate::Quantity(100.0),
            price: crate::Price::new(150.0, crate::Currency::USD),
            timestamp: Utc::now(),
            commission: 1.0,
            slippage: 0.0,
        };
        portfolio.update_from_fill(&fill).unwrap();

        let snapshot = StateManager::portfolio_to_snapshot(&portfolio);
        assert_eq!(snapshot.cash.get(&crate::Currency::USD), Some(&(100_000.0 - 150_00.0 - 1.0)));
        assert_eq!(snapshot.positions.len(), 1);
        assert_eq!(snapshot.positions[&symbol].quantity, 100.0);
    }
}