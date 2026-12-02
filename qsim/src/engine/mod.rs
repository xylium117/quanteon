//! Backtest engine core

pub mod clock;
pub mod data_feed;
pub mod parallel;
pub mod portfolio;
pub mod replay;
pub mod state;

use crate::engine::clock::VirtualClock;
use crate::engine::data_feed::{BarFeed, DataFeed};
use crate::engine::portfolio::Portfolio;
use crate::engine::state::BacktestState;
use crate::execution::ExecutionModelFactory;
use crate::types::*;
use anyhow::Result;
use tracing::{debug, info};
use uuid::Uuid;

/// Main backtest engine
pub struct BacktestEngine {
    config: BacktestConfig,
    clock: VirtualClock,
    data_feed: Box<dyn DataFeed>,
    portfolio: Portfolio,
    execution_model: Box<dyn ExecutionModel>,
    state: BacktestState,
    strategy: Option<Box<dyn Strategy>>,
    event_handlers: Vec<Box<dyn EventHandler>>,
}

impl BacktestEngine {
    pub fn new(config: BacktestConfig) -> Result<Self> {
        let clock = VirtualClock::new(config.start_date, config.end_date);
        let data_feed = Self::create_data_feed(&config)?;
        let portfolio = Portfolio::new(config.initial_capital, config.clone());
        let execution_model =
            ExecutionModelFactory::create(config.execution_model, config.transaction_costs.clone());

        Ok(Self {
            config,
            clock,
            data_feed,
            portfolio,
            execution_model,
            state: BacktestState::new(),
            strategy: None,
            event_handlers: Vec::new(),
        })
    }

    fn create_data_feed(config: &BacktestConfig) -> Result<Box<dyn DataFeed>> {
        // In production, this would connect to qdata providers
        // For now, create a mock feed
        Ok(Box::new(BarFeed::new(
            config.symbols.clone(),
            config.start_date,
            config.end_date,
            config.data_frequency,
        )))
    }

    pub fn with_strategy(mut self, strategy: Box<dyn Strategy>) -> Self {
        self.strategy = Some(strategy);
        self
    }

    pub fn add_event_handler(&mut self, handler: Box<dyn EventHandler>) {
        self.event_handlers.push(handler);
    }

    pub fn run(&mut self) -> Result<BacktestResult> {
        let mut strategy = self
            .strategy
            .take()
            .ok_or_else(|| anyhow::anyhow!("No strategy provided"))?;
        let strategy_name = strategy.name().to_string();

        info!(
            "Starting backtest: {} from {} to {}",
            strategy_name, self.config.start_date, self.config.end_date
        );

        // Initialize strategy
        strategy.on_start(&self.config, &self.portfolio.current_state());

        // Main event loop
        while self.clock.step() {
            let now = self.clock.now();

            // Get market data for current time
            let market_events = self.data_feed.next_events(now)?;

            // Process each market event
            for event in market_events {
                // Update portfolio with latest prices
                self.update_portfolio(&event);

                // Notify handlers
                for handler in &mut self.event_handlers {
                    handler.on_market_event(&event, &self.portfolio.current_state());
                }

                // Generate orders from strategy
                let orders = match &event {
                    MarketEvent::Bar { .. } => {
                        strategy.on_bar(&event, &self.portfolio.current_state())
                    }
                    MarketEvent::Tick { .. } => {
                        strategy.on_tick(&event, &self.portfolio.current_state())
                    }
                    _ => vec![],
                };

                // Process orders through execution
                for mut order in orders {
                    order.backtest_id = self.state.backtest_id;
                    self.process_order(&mut order, &event)?;
                }

                // Record state snapshot
                self.state
                    .record_snapshot(now, &self.portfolio.current_state());
            }

            // Process pending fills (latency simulation)
            self.process_pending_fills()?;
        }

        // Finalize
        let result = strategy.on_end(&self.portfolio.current_state());

        info!("Backtest completed: {}", strategy_name);
        Ok(result)
    }

    fn update_portfolio(&mut self, event: &MarketEvent) {
        let prices = match event {
            MarketEvent::Bar { symbol, close, .. } => {
                let mut p = HashMap::new();
                p.insert(symbol.clone(), *close);
                p
            }
            MarketEvent::Tick { symbol, price, .. } => {
                let mut p = HashMap::new();
                p.insert(symbol.clone(), *price);
                p
            }
            MarketEvent::Quote {
                symbol, bid, ask, ..
            } => {
                let mut p = HashMap::new();
                p.insert(symbol.clone(), (bid + ask) / 2.0);
                p
            }
            _ => HashMap::new(),
        };

        if !prices.is_empty() {
            self.portfolio.update_market_values(&prices);
        }
    }

    fn process_order(&mut self, order: &mut Order, market_event: &MarketEvent) -> Result<()> {
        // Create market snapshot from event
        let snapshot = self.create_snapshot(market_event);

        // Check risk limits
        if !self.portfolio.check_risk_limits(order) {
            order.status = OrderStatus::Rejected;
            return Ok(());
        }

        // Execute order
        let fills = self
            .execution_model
            .execute(order, &snapshot, &self.portfolio.current_state());

        // Apply fills
        for fill in fills {
            self.portfolio.apply_fill(&fill);
            order.filled_quantity += fill.quantity;
            order.avg_fill_price = (order.avg_fill_price * (order.filled_quantity - fill.quantity)
                + fill.price * fill.quantity)
                / order.filled_quantity;
            order.status = if order.filled_quantity >= order.quantity {
                OrderStatus::Filled
            } else {
                OrderStatus::PartiallyFilled
            };
            order.updated_at = fill.timestamp;

            // Notify strategy
            if let Some(ref mut strategy) = self.strategy {
                strategy.on_fill(&fill, &self.portfolio.current_state());
            }

            // Notify handlers
            for handler in &mut self.event_handlers {
                handler.on_fill(&fill, &self.portfolio.current_state());
            }

            // Record trade
            self.state.record_fill(&fill);
        }

        // Handle partial fills - re-queue remaining
        if order.filled_quantity > 0.0 && order.filled_quantity < order.quantity {
            // In a real engine, this would be re-queued for next bar
            debug!(
                "Partial fill: {} / {} for {}",
                order.filled_quantity, order.quantity, order.symbol
            );
        }

        Ok(())
    }

    fn create_snapshot(&self, event: &MarketEvent) -> MarketSnapshot {
        match event {
            MarketEvent::Bar {
                symbol,
                timestamp,
                open,
                high,
                low,
                close,
                volume,
            } => MarketSnapshot {
                timestamp: *timestamp,
                symbol: symbol.clone(),
                bid: None,
                ask: None,
                last: Some(*close),
                bid_size: None,
                ask_size: None,
                volume: Some(*volume),
                open: Some(*open),
                high: Some(*high),
                low: Some(*low),
                vwap: Some((*open + *high + *low + *close) / 4.0),
            },
            MarketEvent::Tick {
                symbol,
                timestamp,
                price,
                volume,
                ..
            } => MarketSnapshot {
                timestamp: *timestamp,
                symbol: symbol.clone(),
                bid: None,
                ask: None,
                last: Some(*price),
                bid_size: None,
                ask_size: None,
                volume: Some(*volume),
                open: None,
                high: None,
                low: None,
                vwap: Some(*price),
            },
            MarketEvent::Quote {
                symbol,
                timestamp,
                bid,
                bid_size,
                ask,
                ask_size,
                ..
            } => MarketSnapshot {
                timestamp: *timestamp,
                symbol: symbol.clone(),
                bid: Some(*bid),
                ask: Some(*ask),
                last: Some((*bid + *ask) / 2.0),
                bid_size: Some(*bid_size),
                ask_size: Some(*ask_size),
                volume: None,
                open: None,
                high: None,
                low: None,
                vwap: None,
            },
            _ => MarketSnapshot {
                timestamp: Utc::now(),
                symbol: String::new(),
                bid: None,
                ask: None,
                last: None,
                bid_size: None,
                ask_size: None,
                volume: None,
                open: None,
                high: None,
                low: None,
                vwap: None,
            },
        }
    }

    fn process_pending_fills(&mut self) -> Result<()> {
        // In a full implementation, this would process fills with latency delay
        Ok(())
    }

    pub fn state(&self) -> &BacktestState {
        &self.state
    }

    pub fn portfolio(&self) -> &Portfolio {
        &self.portfolio
    }

    pub fn clock(&self) -> &VirtualClock {
        &self.clock
    }
}

/// Event handler trait for attaching analytics, logging, etc.
pub trait EventHandler: Send + Sync {
    fn on_market_event(&mut self, event: &MarketEvent, portfolio: &PortfolioState);
    fn on_fill(&mut self, fill: &Fill, portfolio: &PortfolioState);
    fn on_order(&mut self, order: &Order, portfolio: &PortfolioState);
}

/// Analytics event handler
pub struct AnalyticsHandler {
    equity_curve: Vec<EquityPoint>,
    trade_log: Vec<TradeRecord>,
    open_trades: HashMap<String, TradeRecord>,
}

impl AnalyticsHandler {
    pub fn new() -> Self {
        Self {
            equity_curve: Vec::new(),
            trade_log: Vec::new(),
            open_trades: HashMap::new(),
        }
    }

    pub fn equity_curve(&self) -> &[EquityPoint] {
        &self.equity_curve
    }

    pub fn trade_log(&self) -> &[TradeRecord] {
        &self.trade_log
    }
}

impl Default for AnalyticsHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl EventHandler for AnalyticsHandler {
    fn on_market_event(&mut self, _event: &MarketEvent, portfolio: &PortfolioState) {
        self.equity_curve.push(EquityPoint {
            timestamp: portfolio.timestamp,
            equity: portfolio.total_value,
            cash: portfolio.cash,
            positions_value: portfolio.total_value - portfolio.cash,
            leverage: portfolio.leverage,
        });
    }

    fn on_fill(&mut self, fill: &Fill, portfolio: &PortfolioState) {
        let trade_key = format!("{}-{}", fill.symbol, fill.order_id);

        if let Some(mut trade) = self.open_trades.remove(&trade_key) {
            // Closing trade
            trade.exit_time = Some(fill.timestamp);
            trade.exit_price = Some(fill.price);
            trade.pnl = (fill.price - trade.entry_price)
                * trade.quantity
                * if trade.is_long() { 1.0 } else { -1.0 };
            trade.commission += fill.commission;
            trade.duration = trade.exit_time.map(|t| t - trade.entry_time);
            trade.return_pct = trade.pnl / (trade.entry_price * trade.quantity);
            self.trade_log.push(trade);
        } else {
            // Opening trade
            let position = portfolio.positions.get(&fill.symbol);
            let entry_price = position.map(|p| p.avg_cost).unwrap_or(fill.price);

            self.open_trades.insert(
                trade_key,
                TradeRecord {
                    trade_id: Uuid::new_v4(),
                    symbol: fill.symbol.clone(),
                    side: fill.side,
                    entry_time: fill.timestamp,
                    entry_price,
                    exit_time: None,
                    exit_price: None,
                    quantity: fill.quantity,
                    pnl: 0.0,
                    commission: fill.commission,
                    slippage: 0.0, // Would need to calculate from execution model
                    duration: None,
                    return_pct: 0.0,
                    mae: 0.0,
                    mfe: 0.0,
                },
            );
        }
    }

    fn on_order(&mut self, _order: &Order, _portfolio: &PortfolioState) {
        // Track orders if needed
    }
}

use chrono::Utc;
use std::collections::HashMap;
