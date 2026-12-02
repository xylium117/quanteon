//! Deterministic replay and event sourcing for backtesting

use crate::types::*;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Event store for deterministic replay
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventStore {
    events: Vec<StoredEvent>,
    metadata: EventStoreMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredEvent {
    pub sequence: u64,
    pub timestamp: DateTime<Utc>,
    pub event_type: EventType,
    pub payload: Vec<u8>, // Serialized event data
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventType {
    MarketBar,
    MarketTick,
    MarketQuote,
    OrderSubmitted,
    OrderFilled,
    OrderCancelled,
    OrderRejected,
    FillGenerated,
    PortfolioUpdate,
    RiskEvent,
    StrategySignal,
    Custom(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventStoreMetadata {
    pub backtest_id: BacktestId,
    pub created_at: DateTime<Utc>,
    pub total_events: u64,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub symbols: Vec<String>,
    pub schema_version: u32,
}

impl EventStore {
    pub fn new(
        backtest_id: BacktestId,
        symbols: Vec<String>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Self {
        Self {
            events: Vec::new(),
            metadata: EventStoreMetadata {
                backtest_id,
                created_at: Utc::now(),
                total_events: 0,
                start_time: start,
                end_time: end,
                symbols,
                schema_version: 1,
            },
        }
    }

    pub fn append(
        &mut self,
        event_type: EventType,
        payload: Vec<u8>,
        metadata: HashMap<String, String>,
    ) {
        let event = StoredEvent {
            sequence: self.metadata.total_events,
            timestamp: Utc::now(), // Would be virtual time in practice
            event_type,
            payload,
            metadata,
        };
        self.events.push(event);
        self.metadata.total_events += 1;
    }

    pub fn append_with_time(
        &mut self,
        event_type: EventType,
        timestamp: DateTime<Utc>,
        payload: Vec<u8>,
        metadata: HashMap<String, String>,
    ) {
        let event = StoredEvent {
            sequence: self.metadata.total_events,
            timestamp,
            event_type,
            payload,
            metadata,
        };
        self.events.push(event);
        self.metadata.total_events += 1;
    }

    pub fn events(&self) -> &[StoredEvent] {
        &self.events
    }

    pub fn events_after(&self, sequence: u64) -> &[StoredEvent] {
        let idx = self
            .events
            .iter()
            .position(|e| e.sequence >= sequence)
            .unwrap_or(self.events.len());
        &self.events[idx..]
    }

    pub fn events_in_range(&self, start: DateTime<Utc>, end: DateTime<Utc>) -> Vec<&StoredEvent> {
        self.events
            .iter()
            .filter(|e| e.timestamp >= start && e.timestamp <= end)
            .collect()
    }

    pub fn events_by_type(&self, event_type: EventType) -> Vec<&StoredEvent> {
        self.events
            .iter()
            .filter(|e| e.event_type == event_type)
            .collect()
    }

    pub fn metadata(&self) -> &EventStoreMetadata {
        &self.metadata
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let bytes = bincode::serialize(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, bytes)
    }

    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        bincode::deserialize(&bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
    }

    /// Compress event store by removing old events (keep last N)
    pub fn compress(&mut self, keep_last: usize) {
        if self.events.len() > keep_last {
            let drain_count = self.events.len() - keep_last;
            self.events.drain(0..drain_count);
        }
    }
}

/// Replay engine for deterministic backtest reproduction
pub struct ReplayEngine {
    event_store: EventStore,
    current_sequence: u64,
    handlers: HashMap<EventType, Box<dyn ReplayHandler>>,
}

impl ReplayEngine {
    pub fn new(event_store: EventStore) -> Self {
        Self {
            event_store,
            current_sequence: 0,
            handlers: HashMap::new(),
        }
    }

    pub fn register_handler(&mut self, event_type: EventType, handler: Box<dyn ReplayHandler>) {
        self.handlers.insert(event_type, handler);
    }

    pub fn replay(&mut self, from_sequence: Option<u64>) -> Result<ReplayResult> {
        let start_seq = from_sequence.unwrap_or(0);
        let events = self.event_store.events_after(start_seq);

        let mut result = ReplayResult::default();
        let mut processed = 0;

        for event in events {
            self.current_sequence = event.sequence;

            if let Some(handler) = self.handlers.get_mut(&event.event_type) {
                handler.handle(&event, &mut result)?;
            }

            processed += 1;
        }

        result.events_processed = processed;
        result.final_sequence = self.current_sequence;

        Ok(result)
    }

    pub fn replay_range(
        &mut self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<ReplayResult> {
        let events = self.event_store.events_in_range(start, end);

        let mut result = ReplayResult::default();
        let mut processed = 0;

        for event in events {
            self.current_sequence = event.sequence;

            if let Some(handler) = self.handlers.get_mut(&event.event_type) {
                handler.handle(event, &mut result)?;
            }

            processed += 1;
        }

        result.events_processed = processed;
        result.final_sequence = self.current_sequence;

        Ok(result)
    }

    pub fn step(&mut self) -> Result<Option<ReplayResult>> {
        let events = self.event_store.events_after(self.current_sequence);
        if events.is_empty() {
            return Ok(None);
        }

        let event = &events[0];
        self.current_sequence = event.sequence;

        let mut result = ReplayResult::default();
        if let Some(handler) = self.handlers.get_mut(&event.event_type) {
            handler.handle(event, &mut result)?;
        }

        result.events_processed = 1;
        result.final_sequence = self.current_sequence;

        Ok(Some(result))
    }

    pub fn current_sequence(&self) -> u64 {
        self.current_sequence
    }

    pub fn total_events(&self) -> u64 {
        self.event_store.metadata.total_events
    }

    pub fn progress(&self) -> f64 {
        if self.event_store.metadata.total_events == 0 {
            1.0
        } else {
            self.current_sequence as f64 / self.event_store.metadata.total_events as f64
        }
    }
}

/// Trait for handling replayed events
pub trait ReplayHandler: Send + Sync {
    fn handle(
        &mut self,
        event: &StoredEvent,
        result: &mut ReplayResult,
    ) -> Result<(), anyhow::Error>;
}

/// Result of a replay session
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplayResult {
    pub events_processed: usize,
    pub final_sequence: u64,
    pub portfolio_states: Vec<PortfolioState>,
    pub orders: Vec<Order>,
    pub fills: Vec<Fill>,
    pub signals: Vec<StrategySignal>,
    pub errors: Vec<String>,
}

/// Strategy signal for replay
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategySignal {
    pub timestamp: DateTime<Utc>,
    pub symbol: String,
    pub signal_type: SignalType,
    pub strength: f64,
    pub target_weight: Option<f64>,
    pub target_price: Option<f64>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalType {
    Buy,
    Sell,
    CloseLong,
    CloseShort,
    Rebalance,
    StopLoss,
    TakeProfit,
    Custom,
}

/// Replay builder for common configurations
pub struct ReplayBuilder {
    event_store: EventStore,
}

impl ReplayBuilder {
    pub fn new(event_store: EventStore) -> Self {
        Self { event_store }
    }

    pub fn with_portfolio_reconstruction(self) -> Self {
        let _handler = PortfolioReconstructionHandler::new();
        // Would register handler here
        self
    }

    pub fn with_order_reconstruction(self) -> Self {
        self
    }

    pub fn build(self) -> ReplayEngine {
        ReplayEngine::new(self.event_store)
    }
}

/// Handler for reconstructing portfolio state from events
pub struct PortfolioReconstructionHandler {
    portfolio: PortfolioState,
}

impl PortfolioReconstructionHandler {
    pub fn new() -> Self {
        Self {
            portfolio: PortfolioState::new(0.0),
        }
    }

    pub fn portfolio(&self) -> &PortfolioState {
        &self.portfolio
    }
}

impl Default for PortfolioReconstructionHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayHandler for PortfolioReconstructionHandler {
    fn handle(&mut self, event: &StoredEvent, result: &mut ReplayResult) -> Result<()> {
        match event.event_type {
            EventType::OrderFilled | EventType::FillGenerated => {
                if let Ok(fill) = bincode::deserialize::<Fill>(&event.payload) {
                    // Apply fill to portfolio
                    let position = self
                        .portfolio
                        .positions
                        .entry(fill.symbol.clone())
                        .or_insert_with(|| Position::new(fill.symbol.clone()));

                    match fill.side {
                        Side::Buy => {
                            position.quantity += fill.quantity;
                            position.avg_cost = if position.quantity > 0.0 {
                                (position.avg_cost * (position.quantity - fill.quantity)
                                    + fill.price * fill.quantity
                                    + fill.commission)
                                    / position.quantity
                            } else {
                                fill.price
                            };
                        }
                        Side::Sell => {
                            position.quantity -= fill.quantity;
                            if position.quantity > 0.0 {
                                position.realized_pnl += (fill.price - position.avg_cost)
                                    * fill.quantity
                                    - fill.commission;
                            }
                        }
                    }

                    position.last_price = fill.price;
                    position.market_value = position.quantity * fill.price;
                    position.unrealized_pnl = (fill.price - position.avg_cost) * position.quantity;
                    position.last_update = fill.timestamp;

                    let cash_change = match fill.side {
                        Side::Buy => -(fill.price * fill.quantity + fill.commission),
                        Side::Sell => fill.price * fill.quantity - fill.commission,
                    };
                    self.portfolio.cash += cash_change;

                    self.portfolio.total_value = self.portfolio.cash
                        + self
                            .portfolio
                            .positions
                            .values()
                            .map(|p| p.market_value)
                            .sum::<f64>();
                    self.portfolio.total_pnl = self
                        .portfolio
                        .positions
                        .values()
                        .map(|p| p.unrealized_pnl + p.realized_pnl)
                        .sum::<f64>();

                    result.portfolio_states.push(self.portfolio.clone());
                    result.fills.push(fill);
                }
            }
            EventType::PortfolioUpdate => {
                if let Ok(state) = bincode::deserialize::<PortfolioState>(&event.payload) {
                    self.portfolio = state;
                    result.portfolio_states.push(self.portfolio.clone());
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Handler for reconstructing order history
pub struct OrderReconstructionHandler {
    orders: Vec<Order>,
}

impl OrderReconstructionHandler {
    pub fn new() -> Self {
        Self { orders: Vec::new() }
    }

    pub fn orders(&self) -> &[Order] {
        &self.orders
    }
}

impl Default for OrderReconstructionHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayHandler for OrderReconstructionHandler {
    fn handle(&mut self, event: &StoredEvent, result: &mut ReplayResult) -> Result<()> {
        match event.event_type {
            EventType::OrderSubmitted
            | EventType::OrderFilled
            | EventType::OrderCancelled
            | EventType::OrderRejected => {
                if let Ok(order) = bincode::deserialize::<Order>(&event.payload) {
                    self.orders.push(order.clone());
                    result.orders.push(order);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Leakage detection for backtest validation
pub mod leakage {
    use super::*;
    use crate::types::MarketEvent;

    /// Detect potential lookahead bias in backtest results
    pub fn detect_lookahead_bias(
        events: &[StoredEvent],
        strategy_signals: &[StrategySignal],
    ) -> LeakageReport {
        let mut report = LeakageReport::default();

        // Check if any signal was generated before the corresponding market event
        for signal in strategy_signals {
            // Find the market event that should have triggered this signal
            let relevant_events: Vec<_> = events
                .iter()
                .filter(|e| {
                    matches!(
                        e.event_type,
                        EventType::MarketBar | EventType::MarketTick | EventType::MarketQuote
                    )
                })
                .filter(|e| {
                    if let Ok(market_event) = bincode::deserialize::<MarketEvent>(&e.payload) {
                        matches_market_event(&market_event, signal)
                    } else {
                        false
                    }
                })
                .collect();

            for event in relevant_events {
                if event.timestamp > signal.timestamp {
                    report.violations.push(LeakageViolation {
                        signal_time: signal.timestamp,
                        event_time: event.timestamp,
                        symbol: signal.symbol.clone(),
                        violation_type: LeakageType::SignalBeforeEvent,
                        description: format!(
                            "Signal at {} generated before market event at {}",
                            signal.timestamp, event.timestamp
                        ),
                    });
                }
            }
        }

        // Check for future data in signals (e.g., using close price before bar completes)
        for signal in strategy_signals {
            if signal.target_price.is_some()
                && signal.signal_type != SignalType::CloseLong
                && signal.signal_type != SignalType::CloseShort
            {
                // This could be using future price information
                report.warnings.push(LeakageWarning {
                    signal_time: signal.timestamp,
                    symbol: signal.symbol.clone(),
                    warning_type: LeakageType::FuturePriceReference,
                    description: "Signal references target price - verify not using future data"
                        .to_string(),
                });
            }
        }

        report.total_signals_checked = strategy_signals.len();
        report.total_events_checked = events.len();

        report
    }

    fn matches_market_event(event: &MarketEvent, signal: &StrategySignal) -> bool {
        match event {
            MarketEvent::Bar { symbol, .. }
            | MarketEvent::Tick { symbol, .. }
            | MarketEvent::Quote { symbol, .. } => *symbol == signal.symbol,
            _ => false,
        }
    }

    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    pub struct LeakageReport {
        pub violations: Vec<LeakageViolation>,
        pub warnings: Vec<LeakageWarning>,
        pub total_signals_checked: usize,
        pub total_events_checked: usize,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct LeakageViolation {
        pub signal_time: DateTime<Utc>,
        pub event_time: DateTime<Utc>,
        pub symbol: String,
        pub violation_type: LeakageType,
        pub description: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct LeakageWarning {
        pub signal_time: DateTime<Utc>,
        pub symbol: String,
        pub warning_type: LeakageType,
        pub description: String,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum LeakageType {
        SignalBeforeEvent,
        FuturePriceReference,
        FutureVolumeReference,
        FutureIndicatorValue,
        PeekingAtFutureBars,
        DataSnooping,
        Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Fill, LiquidityFlag, Side};
    use chrono::Utc;
    use uuid::Uuid;

    #[test]
    fn test_event_store() {
        let mut store = EventStore::new(
            BacktestId::new(),
            vec!["AAPL".to_string()],
            Utc::now(),
            Utc::now() + chrono::Duration::days(1),
        );

        let fill = Fill {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            symbol: "AAPL".to_string(),
            side: Side::Buy,
            quantity: 100.0,
            price: 150.0,
            commission: 1.0,
            timestamp: Utc::now(),
            liquidity: LiquidityFlag::Taker,
        };

        let payload = bincode::serialize(&fill).unwrap();
        store.append(EventType::FillGenerated, payload, HashMap::new());

        assert_eq!(store.metadata.total_events, 1);
        assert_eq!(store.events.len(), 1);
    }

    #[test]
    fn test_replay_engine() {
        let mut store = EventStore::new(
            BacktestId::new(),
            vec!["AAPL".to_string()],
            Utc::now(),
            Utc::now() + chrono::Duration::days(1),
        );

        let fill = Fill {
            id: Uuid::new_v4(),
            order_id: Uuid::new_v4(),
            symbol: "AAPL".to_string(),
            side: Side::Buy,
            quantity: 100.0,
            price: 150.0,
            commission: 1.0,
            timestamp: Utc::now(),
            liquidity: LiquidityFlag::Taker,
        };

        let payload = bincode::serialize(&fill).unwrap();
        store.append(EventType::FillGenerated, payload, HashMap::new());

        let mut engine = ReplayEngine::new(store);
        engine.register_handler(
            EventType::FillGenerated,
            Box::new(PortfolioReconstructionHandler::new()),
        );

        let result = engine.replay(None).unwrap();
        assert_eq!(result.events_processed, 1);
        assert_eq!(result.fills.len(), 1);
    }
}
