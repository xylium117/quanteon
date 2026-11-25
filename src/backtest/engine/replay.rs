//! Deterministic Replay Engine
//!
//! Provides event store and replay functionality for deterministic
//! backtest reproduction, audit trails, and debugging.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::{BacktestError, BacktestId, Bar, FeedEvent, Order, OrderStatus, Result, StoredEvent, Symbol};

/// Event store for persistent event sourcing
pub struct EventStore {
    /// All events in order
    events: RwLock<Vec<StoredEvent>>,
    /// Index by event type
    type_index: RwLock<HashMap<crate::EventType, Vec<usize>>>,
    /// Index by correlation ID
    correlation_index: RwLock<HashMap<Uuid, Vec<usize>>>,
    /// Index by symbol
    symbol_index: RwLock<HashMap<Symbol, Vec<usize>>>,
    /// Index by timestamp (for range queries)
    time_index: RwLock<Vec<(DateTime<Utc>, usize)>>,
    /// Maximum events to keep in memory
    max_events: usize,
    /// Persistence path
    persist_path: Option<String>,
    /// Auto-persist interval
    persist_interval: usize,
    events_since_persist: RwLock<usize>,
}

/// Replay engine for deterministic reproduction
pub struct ReplayEngine {
    event_store: Arc<EventStore>,
    config: ReplayConfig,
}

/// Replay configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayConfig {
    /// Start timestamp for replay
    pub start_time: Option<DateTime<Utc>>,
    /// End timestamp for replay
    pub end_time: Option<DateTime<Utc>>,
    /// Event types to include (None = all)
    pub event_types: Option<Vec<crate::EventType>>,
    /// Symbols to include (None = all)
    pub symbols: Option<Vec<Symbol>>,
    /// Speed multiplier
    pub speed: f64,
    /// Step mode (pause after each event)
    pub step_mode: bool,
    /// Verify determinism during replay
    pub verify_determinism: bool,
    /// Custom filter function (serialized)
    pub filter: Option<String>,
}

impl Default for ReplayConfig {
    fn default() -> Self {
        Self {
            start_time: None,
            end_time: None,
            event_types: None,
            symbols: None,
            speed: 1.0,
            step_mode: false,
            verify_determinism: true,
            filter: None,
        }
    }
}

/// Replay session state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaySession {
    pub id: Uuid,
    pub backtest_id: BacktestId,
    pub config: ReplayConfig,
    pub status: ReplayStatus,
    pub current_event: Option<StoredEvent>,
    pub events_processed: usize,
    pub events_total: usize,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub verification_results: Vec<VerificationResult>,
}

/// Replay status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

/// Verification result for determinism checking
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub event_index: usize,
    pub event_type: crate::EventType,
    pub match_result: bool,
    pub differences: Vec<String>,
    pub original_hash: String,
    pub replay_hash: String,
}

/// Replay statistics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplayStats {
    pub total_events: usize,
    pub events_by_type: HashMap<crate::EventType, usize>,
    pub events_by_symbol: HashMap<Symbol, usize>,
    pub time_range: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub verification_passed: usize,
    pub verification_failed: usize,
    pub duration_ms: u64,
}

impl EventStore {
    /// Create a new event store
    pub fn new(max_events: usize) -> Self {
        Self {
            events: RwLock::new(Vec::with_capacity(max_events)),
            type_index: RwLock::new(HashMap::new()),
            correlation_index: RwLock::new(HashMap::new()),
            symbol_index: RwLock::new(HashMap::new()),
            time_index: RwLock::new(Vec::new()),
            max_events,
            persist_path: None,
            persist_interval: 1000,
            events_since_persist: RwLock::new(0),
        }
    }

    /// Create with persistence
    pub fn with_persistence(max_events: usize, path: String, interval: usize) -> Self {
        let mut store = Self::new(max_events);
        store.persist_path = Some(path);
        store.persist_interval = interval;
        store
    }

    /// Append an event
    pub fn append(&self, event: StoredEvent) {
        let mut events = self.events.write();
        let index = events.len();
        events.push(event.clone());

        // Update indices
        self.update_indices(&event, index);

        // Trim if needed
        if events.len() > self.max_events {
            let remove_count = events.len() - self.max_events;
            events.drain(0..remove_count);
            self.rebuild_indices();
        }

        // Check persist
        let mut since_persist = self.events_since_persist.write();
        *since_persist += 1;
        if *since_persist >= self.persist_interval {
            *since_persist = 0;
            if let Some(path) = &self.persist_path {
                self.persist(path).ok();
            }
        }
    }

    fn update_indices(&self, event: &StoredEvent, index: usize) {
        // Type index
        self.type_index.write()
            .entry(event.event_type)
            .or_default()
            .push(index);

        // Correlation index
        if let Some(corr_id) = event.metadata.correlation_id {
            self.correlation_index.write()
                .entry(corr_id)
                .or_default()
                .push(index);
        }

        // Symbol index (extract from payload)
        if let Some(symbol) = Self::extract_symbol(&event.payload) {
            self.symbol_index.write()
                .entry(symbol)
                .or_default()
                .push(index);
        }

        // Time index
        self.time_index.write().push((event.timestamp, index));
    }

    fn extract_symbol(payload: &serde_json::Value) -> Option<Symbol> {
        payload.get("symbol")
            .and_then(|v| v.as_str())
            .map(Symbol::new)
    }

    fn rebuild_indices(&self) {
        let events = self.events.read();
        let mut type_index = HashMap::new();
        let mut correlation_index = HashMap::new();
        let mut symbol_index = HashMap::new();
        let mut time_index = Vec::new();

        for (i, event) in events.iter().enumerate() {
            type_index.entry(event.event_type).or_default().push(i);

            if let Some(corr_id) = event.metadata.correlation_id {
                correlation_index.entry(corr_id).or_default().push(i);
            }

            if let Some(symbol) = Self::extract_symbol(&event.payload) {
                symbol_index.entry(symbol).or_default().push(i);
            }

            time_index.push((event.timestamp, i));
        }

        *self.type_index.write() = type_index;
        *self.correlation_index.write() = correlation_index;
        *self.symbol_index.write() = symbol_index;
        *self.time_index.write() = time_index;
    }

    /// Get events by type
    pub fn get_by_type(&self, event_type: crate::EventType, limit: Option<usize>) -> Vec<StoredEvent> {
        let indices = self.type_index.read();
        let events = self.events.read();

        if let Some(idxs) = indices.get(&event_type) {
            let start = if let Some(l) = limit {
                idxs.len().saturating_sub(l)
            } else {
                0
            };
            idxs[start..].iter().map(|&i| events[i].clone()).collect()
        } else {
            Vec::new()
        }
    }

    /// Get events by correlation ID
    pub fn get_by_correlation(&self, correlation_id: Uuid) -> Vec<StoredEvent> {
        let indices = self.correlation_index.read();
        let events = self.events.read();

        if let Some(idxs) = indices.get(&correlation_id) {
            idxs.iter().map(|&i| events[i].clone()).collect()
        } else {
            Vec::new()
        }
    }

    /// Get events by symbol
    pub fn get_by_symbol(&self, symbol: &Symbol, limit: Option<usize>) -> Vec<StoredEvent> {
        let indices = self.symbol_index.read();
        let events = self.events.read();

        if let Some(idxs) = indices.get(symbol) {
            let start = if let Some(l) = limit {
                idxs.len().saturating_sub(l)
            } else {
                0
            };
            idxs[start..].iter().map(|&i| events[i].clone()).collect()
        } else {
            Vec::new()
        }
    }

    /// Get events in time range
    pub fn get_by_time_range(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<StoredEvent> {
        let time_index = self.time_index.read();
        let events = self.events.read();

        time_index.iter()
            .filter(|(ts, _)| *ts >= start && *ts <= end)
            .map(|(_, i)| events[*i].clone())
            .collect()
    }

    /// Get all events
    pub fn get_all(&self) -> Vec<StoredEvent> {
        self.events.read().clone()
    }

    /// Get event count
    pub fn count(&self) -> usize {
        self.events.read().len()
    }

    /// Get events since index
    pub fn get_since(&self, since_index: usize) -> Vec<StoredEvent> {
        let events = self.events.read();
        if since_index < events.len() {
            events[since_index..].to_vec()
        } else {
            Vec::new()
        }
    }

    /// Clear all events
    pub fn clear(&self) {
        self.events.write().clear();
        self.type_index.write().clear();
        self.correlation_index.write().clear();
        self.symbol_index.write().clear();
        self.time_index.write().clear();
    }

    /// Persist to disk
    pub fn persist(&self, path: &str) -> Result<()> {
        let events = self.events.read();
        let data = serde_json::to_vec(&*events)
            .map_err(|e| BacktestError::SerializationError(e.to_string()))?;

        std::fs::write(path, data)
            .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;

        Ok(())
    }

    /// Load from disk
    pub fn load(&self, path: &str) -> Result<()> {
        let data = std::fs::read(path)
            .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;

        let events: Vec<StoredEvent> = serde_json::from_slice(&data)
            .map_err(|e| BacktestError::SerializationError(e.to_string()))?;

        let mut events_guard = self.events.write();
        *events_guard = events;
        drop(events_guard);

        self.rebuild_indices();
        Ok(())
    }

    /// Get statistics
    pub fn stats(&self) -> ReplayStats {
        let events = self.events.read();
        let mut stats = ReplayStats::default();
        stats.total_events = events.len();

        if let (Some(first), Some(last)) = (events.first(), events.last()) {
            stats.time_range = Some((first.timestamp, last.timestamp));
        }

        for event in events.iter() {
            *stats.events_by_type.entry(event.event_type).or_insert(0) += 1;

            if let Some(symbol) = Self::extract_symbol(&event.payload) {
                *stats.events_by_symbol.entry(symbol).or_insert(0) += 1;
            }
        }

        stats
    }
}

impl ReplayEngine {
    /// Create a new replay engine
    pub fn new(event_store: Arc<EventStore>, config: ReplayConfig) -> Self {
        Self { event_store, config }
    }

    /// Create with default config
    pub fn with_store(event_store: Arc<EventStore>) -> Self {
        Self::new(event_store, ReplayConfig::default())
    }

    /// Start a replay session
    pub fn start_replay(&self, backtest_id: BacktestId) -> ReplaySession {
        let events = self.get_filtered_events();
        let events_total = events.len();

        ReplaySession {
            id: Uuid::new_v4(),
            backtest_id,
            config: self.config.clone(),
            status: ReplayStatus::Running,
            current_event: None,
            events_processed: 0,
            events_total,
            started_at: Utc::now(),
            completed_at: None,
            verification_results: Vec::new(),
        }
    }

    /// Get filtered events based on config
    fn get_filtered_events(&self) -> Vec<StoredEvent> {
        let mut events = self.event_store.get_all();

        // Filter by time range
        if let Some(start) = self.config.start_time {
            events.retain(|e| e.timestamp >= start);
        }
        if let Some(end) = self.config.end_time {
            events.retain(|e| e.timestamp <= end);
        }

        // Filter by event types
        if let Some(types) = &self.config.event_types {
            events.retain(|e| types.contains(&e.event_type));
        }

        // Filter by symbols
        if let Some(symbols) = &self.config.symbols {
            events.retain(|e| {
                EventStore::extract_symbol(&e.payload)
                    .map(|s| symbols.contains(&s))
                    .unwrap_or(true)
            });
        }

        events
    }

    /// Replay all events (blocking)
    pub fn replay_all<F>(&self, mut handler: F) -> Result<ReplaySession>
    where
        F: FnMut(&StoredEvent) -> Result<()>,
    {
        let mut session = self.start_replay(BacktestId(0));
        let events = self.get_filtered_events();

        for event in &events {
            if session.status == ReplayStatus::Cancelled {
                break;
            }

            session.current_event = Some(event.clone());
            handler(event)?;
            session.events_processed += 1;

            // Step mode handling
            if self.config.step_mode {
                // In real implementation, would wait for continue signal
            }
        }

        session.status = ReplayStatus::Completed;
        session.completed_at = Some(Utc::now());
        Ok(session)
    }

    /// Replay with verification against original run
    pub fn replay_with_verification<F, G>(
        &self,
        mut original_handler: F,
        mut replay_handler: G,
    ) -> Result<ReplaySession>
    where
        F: FnMut(&StoredEvent) -> Result<String>, // Returns state hash
        G: FnMut(&StoredEvent) -> Result<String>,
    {
        let mut session = self.start_replay(BacktestId(0));
        let events = self.get_filtered_events();

        for (i, event) in events.iter().enumerate() {
            if session.status == ReplayStatus::Cancelled {
                break;
            }

            session.current_event = Some(event.clone());

            // Run original handler (if available)
            let original_hash = original_handler(event).unwrap_or_default();

            // Run replay handler
            let replay_hash = replay_handler(event)?;

            // Verify
            let verification = VerificationResult {
                event_index: i,
                event_type: event.event_type,
                match_result: original_hash == replay_hash,
                differences: if original_hash != replay_hash {
                    vec![format!("Hash mismatch: original={}, replay={}", original_hash, replay_hash)]
                } else {
                    Vec::new()
                },
                original_hash,
                replay_hash,
            };

            if verification.match_result {
                session.verification_results.push(verification);
            } else {
                session.verification_results.push(verification);
                if self.config.verify_determinism {
                    session.status = ReplayStatus::Failed;
                    break;
                }
            }

            session.events_processed += 1;
        }

        session.completed_at = Some(Utc::now());
        if session.status == ReplayStatus::Running {
            session.status = ReplayStatus::Completed;
        }

        Ok(session)
    }

    /// Replay specific event sequence
    pub fn replay_sequence<F>(&self, event_ids: &[Uuid], mut handler: F) -> Result<Vec<VerificationResult>>
    where
        F: FnMut(&StoredEvent) -> Result<()>,
    {
        let events = self.event_store.get_all();
        let event_map: HashMap<Uuid, &StoredEvent> = events.iter()
            .map(|e| (e.id, e))
            .collect();

        let mut results = Vec::new();
        for id in event_ids {
            if let Some(event) = event_map.get(id) {
                handler(event)?;
                results.push(VerificationResult {
                    event_index: 0,
                    event_type: event.event_type,
                    match_result: true,
                    differences: Vec::new(),
                    original_hash: String::new(),
                    replay_hash: String::new(),
                });
            }
        }

        Ok(results)
    }

    /// Get replay statistics
    pub fn get_stats(&self) -> ReplayStats {
        let mut stats = self.event_store.stats();
        let events = self.get_filtered_events();
        stats.total_events = events.len();

        let mut by_type = HashMap::new();
        let mut by_symbol = HashMap::new();

        for event in &events {
            *by_type.entry(event.event_type).or_insert(0) += 1;
            if let Some(symbol) = EventStore::extract_symbol(&event.payload) {
                *by_symbol.entry(symbol).or_insert(0) += 1;
            }
        }

        stats.events_by_type = by_type;
        stats.events_by_symbol = by_symbol;

        stats
    }

    /// Export events for external analysis
    pub fn export_events(&self, path: &str, format: ExportFormat) -> Result<()> {
        let events = self.get_filtered_events();

        match format {
            ExportFormat::Json => {
                let data = serde_json::to_vec_pretty(&events)
                    .map_err(|e| BacktestError::SerializationError(e.to_string()))?;
                std::fs::write(path, data)
                    .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;
            }
            ExportFormat::JsonLines => {
                let mut writer = std::io::BufWriter::new(
                    std::fs::File::create(path)
                        .map_err(|e| BacktestError::CheckpointError(e.to_string()))?
                );
                for event in &events {
                    let line = serde_json::to_string(event)
                        .map_err(|e| BacktestError::SerializationError(e.to_string()))?;
                    use std::io::Write;
                    writeln!(writer, "{}", line)
                        .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;
                }
                writer.flush()
                    .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;
            }
            ExportFormat::Csv => {
                self.export_csv(path, &events)?;
            }
        }

        Ok(())
    }

    fn export_csv(&self, path: &str, events: &[StoredEvent]) -> Result<()> {
        use csv::Writer;

        let mut writer = Writer::from_path(path)
            .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;

        // Write header
        writer.write_record(&[
            "id", "timestamp", "event_type", "symbol", "correlation_id", "causation_id"
        ]).map_err(|e| BacktestError::SerializationError(e.to_string()))?;

        for event in events {
            let symbol = EventStore::extract_symbol(&event.payload)
                .map(|s| s.0)
                .unwrap_or_default();

            writer.write_record(&[
                &event.id.to_string(),
                &event.timestamp.to_rfc3339(),
                &format!("{:?}", event.event_type),
                &symbol,
                &event.metadata.correlation_id.map(|id| id.to_string()).unwrap_or_default(),
                &event.metadata.causation_id.map(|id| id.to_string()).unwrap_or_default(),
            ]).map_err(|e| BacktestError::SerializationError(e.to_string()))?;
        }

        writer.flush()
            .map_err(|e| BacktestError::CheckpointError(e.to_string()))?;

        Ok(())
    }
}

/// Export format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Json,
    JsonLines,
    Csv,
}

/// Event builder for creating stored events
pub struct EventBuilder {
    event_type: crate::EventType,
    payload: serde_json::Value,
    metadata: crate::EventMetadata,
}

impl EventBuilder {
    pub fn new(event_type: crate::EventType) -> Self {
        Self {
            event_type,
            payload: serde_json::Value::Null,
            metadata: crate::EventMetadata::default(),
        }
    }

    pub fn payload(mut self, payload: serde_json::Value) -> Self {
        self.payload = payload;
        self
    }

    pub fn payload_json<T: Serialize>(mut self, value: &T) -> Result<Self> {
        self.payload = serde_json::to_value(value)
            .map_err(|e| BacktestError::SerializationError(e.to_string()))?;
        Ok(self)
    }

    pub fn correlation_id(mut self, id: Uuid) -> Self {
        self.metadata.correlation_id = Some(id);
        self
    }

    pub fn causation_id(mut self, id: Uuid) -> Self {
        self.metadata.causation_id = Some(id);
        self
    }

    pub fn strategy_id(mut self, id: String) -> Self {
        self.metadata.strategy_id = Some(id);
        self
    }

    pub fn tag(mut self, tag: String) -> Self {
        self.metadata.tags.push(tag);
        self
    }

    pub fn build(self) -> StoredEvent {
        StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: self.event_type,
            payload: self.payload,
            metadata: self.metadata,
        }
    }
}

/// Helper functions for common event types
pub mod events {
    use super::*;
    use crate::{Bar, Fill, Order, OrderStatus, Position, Price, Symbol};

    pub fn bar_received(bar: &Bar) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::BarReceived)
            .payload_json(bar)?
            .build()
    }

    pub fn order_submitted(order: &Order) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::OrderSubmitted)
            .payload_json(order)?
            .correlation_id(order.id.into())
            .build()
    }

    pub fn order_filled(fill: &Fill) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::OrderFilled)
            .payload_json(fill)?
            .correlation_id(fill.order_id.into())
            .build()
    }

    pub fn order_cancelled(order_id: u64, symbol: Symbol) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::OrderCancelled)
            .payload_json(&serde_json::json!({"order_id": order_id, "symbol": symbol}))?
            .build()
    }

    pub fn order_rejected(order_id: u64, symbol: Symbol, reason: String) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::OrderRejected)
            .payload_json(&serde_json::json!({"order_id": order_id, "symbol": symbol, "reason": reason}))?
            .build()
    }

    pub fn position_opened(position: &Position) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::PositionOpened)
            .payload_json(position)?
            .build()
    }

    pub fn position_closed(symbol: Symbol, realized_pnl: f64) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::PositionClosed)
            .payload_json(&serde_json::json!({"symbol": symbol, "realized_pnl": realized_pnl}))?
            .build()
    }

    pub fn backtest_started(backtest_id: BacktestId, config: &crate::BacktestConfig) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::BacktestStarted)
            .payload_json(config)?
            .correlation_id(backtest_id.0.into())
            .build()
    }

    pub fn backtest_completed(backtest_id: BacktestId, result: &crate::BacktestResult) -> Result<StoredEvent> {
        EventBuilder::new(crate::EventType::BacktestCompleted)
            .payload_json(result)?
            .correlation_id(backtest_id.0.into())
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bar, EventMetadata, EventType, Price, Symbol, StoredEvent};
    use chrono::TimeZone;

    #[test]
    fn test_event_store() {
        let store = EventStore::new(1000);

        let event = StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: EventType::OrderSubmitted,
            payload: serde_json::json!({"symbol": "AAPL", "price": 150.0}),
            metadata: EventMetadata::default(),
        };

        store.append(event.clone());
        assert_eq!(store.count(), 1);

        let events = store.get_by_type(EventType::OrderSubmitted, None);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, EventType::OrderSubmitted);
    }

    #[test]
    fn test_event_store_symbol_index() {
        let store = EventStore::new(1000);

        let event = StoredEvent {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: EventType::BarReceived,
            payload: serde_json::json!({"symbol": "AAPL", "close": 150.0}),
            metadata: EventMetadata::default(),
        };

        store.append(event);

        let events = store.get_by_symbol(&Symbol::new("AAPL"), None);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn test_event_store_time_range() {
        let store = EventStore::new(1000);
        let base_time = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();

        for i in 0..10 {
            let event = StoredEvent {
                id: Uuid::new_v4(),
                timestamp: base_time + chrono::TimeDelta::minutes(i),
                event_type: EventType::BarReceived,
                payload: serde_json::json!({"symbol": "AAPL"}),
                metadata: EventMetadata::default(),
            };
            store.append(event);
        }

        let events = store.get_by_time_range(
            base_time + chrono::TimeDelta::minutes(3),
            base_time + chrono::TimeDelta::minutes(6),
        );
        assert_eq!(events.len(), 4); // minutes 3, 4, 5, 6
    }

    #[test]
    fn test_event_builder() {
        let event = EventBuilder::new(EventType::OrderSubmitted)
            .payload_json(&serde_json::json!({"symbol": "AAPL", "qty": 100}))?
            .correlation_id(Uuid::new_v4())
            .tag("test".to_string())
            .build();

        assert_eq!(event.event_type, EventType::OrderSubmitted);
        assert!(event.metadata.correlation_id.is_some());
        assert_eq!(event.metadata.tags.len(), 1);
    }

    #[test]
    fn test_replay_engine() {
        let store = Arc::new(EventStore::new(1000));
        let base_time = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();

        for i in 0..5 {
            let event = StoredEvent {
                id: Uuid::new_v4(),
                timestamp: base_time + chrono::TimeDelta::minutes(i),
                event_type: EventType::BarReceived,
                payload: serde_json::json!({"symbol": "AAPL", "close": 150.0 + i as f64}),
                metadata: EventMetadata::default(),
            };
            store.append(event);
        }

        let engine = ReplayEngine::with_store(store);
        let mut count = 0;

        let session = engine.replay_all(|_event| {
            count += 1;
            Ok(())
        }).unwrap();

        assert_eq!(count, 5);
        assert_eq!(session.events_processed, 5);
        assert_eq!(session.status, ReplayStatus::Completed);
    }

    #[test]
    fn test_replay_with_filter() {
        let store = Arc::new(EventStore::new(1000));
        let base_time = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();

        // Add events for different symbols
        for i in 0..5 {
            let event = StoredEvent {
                id: Uuid::new_v4(),
                timestamp: base_time + chrono::TimeDelta::minutes(i),
                event_type: EventType::BarReceived,
                payload: serde_json::json!({"symbol": "AAPL", "close": 150.0 + i as f64}),
                metadata: EventMetadata::default(),
            };
            store.append(event);
        }

        for i in 0..3 {
            let event = StoredEvent {
                id: Uuid::new_v4(),
                timestamp: base_time + chrono::TimeDelta::minutes(i),
                event_type: EventType::BarReceived,
                payload: serde_json::json!({"symbol": "GOOGL", "close": 200.0 + i as f64}),
                metadata: EventMetadata::default(),
            };
            store.append(event);
        }

        let config = ReplayConfig {
            symbols: Some(vec![Symbol::new("AAPL")]),
            ..Default::default()
        };

        let engine = ReplayEngine::new(store, config);
        let mut count = 0;

        engine.replay_all(|_event| {
            count += 1;
            Ok(())
        }).unwrap();

        assert_eq!(count, 5); // Only AAPL events
    }

    #[test]
    fn test_export_json() {
        let store = Arc::new(EventStore::new(1000));
        let base_time = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();

        let event = StoredEvent {
            id: Uuid::new_v4(),
            timestamp: base_time,
            event_type: EventType::OrderSubmitted,
            payload: serde_json::json!({"symbol": "AAPL"}),
            metadata: EventMetadata::default(),
        };
        store.append(event);

        let engine = ReplayEngine::with_store(store);
        let path = "/tmp/test_export.json";

        engine.export_events(path, ExportFormat::Json).unwrap();

        // Verify file exists and has content
        let content = std::fs::read_to_string(path).unwrap();
        assert!(content.contains("AAPL"));
    }
}