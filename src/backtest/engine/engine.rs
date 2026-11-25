//! Backtest Engine Core
//!
//! Main engine orchestrating all components: clock, data feed, portfolio,
//! execution, state management, and replay.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use crossbeam::channel::{bounded, Receiver, Sender};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::{
    BacktestError, BacktestId, Bar, ClockConfig, ClockState, DataFeed, FeedEvent,
    Fill, FxRate, FxRateTable, Order, OrderSide, OrderStatus, OrderType, ParallelRunner,
    ParameterSweep, Portfolio, PortfolioConfig, Price, Quantity, ReplayConfig, ReplayEngine,
    Result, Strategy, StrategyContext, Symbol, TimeInForce, VirtualClock,
    state::{BacktestState, BacktestMetrics, Checkpoint, CheckpointTrigger, StateManager, StateManagerConfig},
    parallel::ParallelResults,
    replay::{EventStore, events},
};

/// Backtest configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    pub backtest_id: BacktestId,
    pub name: String,
    pub description: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub symbols: Vec<Symbol>,
    pub initial_capital: f64,
    pub base_currency: crate::Currency,
    pub commission_per_share: f64,
    pub commission_min: f64,
    pub slippage_bps: f64,
    pub max_leverage: f64,
    pub max_position_pct: f64,
    pub enable_margin: bool,
    pub margin_call_buffer_pct: f64,
    pub data_config: DataFeedConfig,
    pub clock_config: ClockConfig,
    pub state_config: StateManagerConfig,
    pub parallel_config: Option<ParallelConfig>,
    pub custom: serde_json::Value,
}

/// Data feed configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataFeedConfig {
    pub feed_type: String, // "bar", "tick", "synthetic"
    pub bar_interval: Option<chrono::TimeDelta>,
    pub include_ticks: bool,
    pub fill_gaps: bool,
    pub gap_threshold: chrono::TimeDelta,
    pub data_source: crate::DataSource,
}

/// Parallel execution config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParallelConfig {
    pub num_threads: usize,
    pub chunk_size: usize,
}

/// Backtest result
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BacktestResult {
    pub backtest_id: BacktestId,
    pub name: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub duration_ms: u64,
    pub initial_capital: f64,
    pub final_equity: f64,
    pub total_return: f64,
    pub total_return_pct: f64,
    pub annualized_return: f64,
    pub sharpe_ratio: Option<f64>,
    pub sortino_ratio: Option<f64>,
    pub calmar_ratio: Option<f64>,
    pub max_drawdown: f64,
    pub max_drawdown_pct: f64,
    pub total_trades: u64,
    pub winning_trades: u64,
    pub losing_trades: u64,
    pub win_rate: f64,
    pub avg_win: f64,
    pub avg_loss: f64,
    pub profit_factor: f64,
    pub total_commission: f64,
    pub total_slippage: f64,
    pub total_volume: f64,
    pub equity_curve: Vec<EquityPoint>,
    pub trade_log: Vec<TradeRecord>,
    pub daily_returns: Vec<DailyReturn>,
    pub metrics: BacktestMetrics,
    pub config_snapshot: serde_json::Value,
}

/// Equity curve point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub timestamp: DateTime<Utc>,
    pub equity: f64,
    pub cash: f64,
    pub positions_value: f64,
    pub drawdown: f64,
    pub drawdown_pct: f64,
}

/// Trade record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub trade_id: Uuid,
    pub symbol: Symbol,
    pub side: OrderSide,
    pub quantity: Quantity,
    pub entry_price: Price,
    pub exit_price: Price,
    pub entry_time: DateTime<Utc>,
    pub exit_time: DateTime<Utc>,
    pub pnl: f64,
    pub pnl_pct: f64,
    pub commission: f64,
    pub slippage: f64,
    pub duration: chrono::TimeDelta,
}

/// Daily return
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyReturn {
    pub date: chrono::NaiveDate,
    pub return_pct: f64,
    pub equity_start: f64,
    pub equity_end: f64,
}

/// Execution engine for order matching
struct ExecutionEngine {
    config: BacktestConfig,
    portfolio: Arc<RwLock<Portfolio>>,
    fx_rates: Arc<RwLock<FxRateTable>>,
    order_sender: Sender<Order>,
    execution_receiver: Receiver<ExecutionReport>,
    pending_orders: RwLock<HashMap<u64, Order>>,
    order_counter: std::sync::atomic::AtomicU64,
    fills: RwLock<Vec<Fill>>,
}

/// Execution report
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExecutionReport {
    pub order_id: u64,
    pub status: OrderStatus,
    pub filled_quantity: Quantity,
    pub avg_fill_price: Option<Price>,
    pub remaining_quantity: Quantity,
    pub fills: Vec<Fill>,
    pub timestamp: DateTime<Utc>,
    pub error: Option<String>,
}

impl ExecutionEngine {
    fn new(
        config: BacktestConfig,
        portfolio: Arc<RwLock<Portfolio>>,
        fx_rates: Arc<RwLock<FxRateTable>>,
    ) -> (Self, Sender<Order>, Receiver<ExecutionReport>) {
        let (order_tx, order_rx) = bounded(1000);
        let (exec_tx, exec_rx) = bounded(1000);

        let engine = Self {
            config,
            portfolio,
            fx_rates,
            order_sender: order_tx.clone(),
            execution_receiver: exec_rx,
            pending_orders: RwLock::new(HashMap::new()),
            order_counter: std::sync::atomic::AtomicU64::new(1),
            fills: RwLock::new(Vec::new()),
        };

        // Spawn execution loop
        let mut exec_engine = engine.clone();
        std::thread::spawn(move || {
            exec_engine.run_execution_loop(order_rx, exec_tx);
        });

        (engine, order_tx, exec_rx)
    }

    fn run_execution_loop(
        &mut self,
        order_rx: Receiver<Order>,
        exec_tx: Sender<ExecutionReport>,
    ) {
        while let Ok(order) = order_rx.recv() {
            let report = self.process_order(order);
            exec_tx.send(report).ok();
        }
    }

    fn process_order(&mut self, mut order: Order) -> ExecutionReport {
        // Assign order ID
        order.id = self.order_counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Store pending order
        self.pending_orders.write().insert(order.id, order.clone());

        // Simple execution model: fill at current market price with slippage
        let portfolio = self.portfolio.read();
        let current_price = portfolio.current_bar(&order.symbol)
            .map(|b| b.close)
            .unwrap_or(Price::new(0.0, order.price.as_ref().map(|p| p.currency).unwrap_or(crate::Currency::USD)));

        drop(portfolio);

        if current_price.amount <= 0.0 {
            return ExecutionReport {
                order_id: order.id,
                status: OrderStatus::Rejected,
                filled_quantity: Quantity(0.0),
                avg_fill_price: None,
                remaining_quantity: order.quantity,
                fills: Vec::new(),
                timestamp: Utc::now(),
                error: Some("No market price available".to_string()),
            };
        }

        // Calculate fill price with slippage
        let slippage_factor = 1.0 + (self.config.slippage_bps / 10000.0) * if order.side == OrderSide::Buy { 1.0 } else { -1.0 };
        let fill_price = Price::new(
            current_price.amount * slippage_factor,
            current_price.currency,
        );

        // Check margin
        let margin_check = self.check_margin(&order, fill_price);
        if !margin_check.sufficient {
            return ExecutionReport {
                order_id: order.id,
                status: OrderStatus::Rejected,
                filled_quantity: Quantity(0.0),
                avg_fill_price: None,
                remaining_quantity: order.quantity,
                fills: Vec::new(),
                timestamp: Utc::now(),
                error: Some("Insufficient margin".to_string()),
            };
        }

        // Execute fill
        let fill = Fill {
            order_id: order.id,
            symbol: order.symbol.clone(),
            side: order.side,
            quantity: order.quantity,
            price: fill_price,
            timestamp: Utc::now(),
            commission: self.calculate_commission(&order, fill_price),
            slippage: (fill_price.amount - current_price.amount).abs() * order.quantity.0,
        };

        // Update portfolio
        self.portfolio.write().update_from_fill(&fill).ok();

        // Record fill
        self.fills.write().push(fill.clone());

        // Remove from pending
        self.pending_orders.write().remove(&order.id);

        ExecutionReport {
            order_id: order.id,
            status: OrderStatus::Filled,
            filled_quantity: order.quantity,
            avg_fill_price: Some(fill_price),
            remaining_quantity: Quantity(0.0),
            fills: vec![fill],
            timestamp: Utc::now(),
            error: None,
        }
    }

    fn check_margin(&self, order: &Order, price: Price) -> crate::MarginCheckResult {
        self.portfolio.read().check_margin(order, price).unwrap_or(crate::MarginCheckResult {
            sufficient: true,
            required_margin: 0.0,
            available_margin: f64::MAX,
            margin_after: f64::MAX,
        })
    }

    fn calculate_commission(&self, order: &Order, price: Price) -> f64 {
        let notional = order.quantity.0 * price.amount;
        let commission = notional * (self.config.commission_per_share / price.amount.max(1.0));
        commission.max(self.config.commission_min)
    }

    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            portfolio: self.portfolio.clone(),
            fx_rates: self.fx_rates.clone(),
            order_sender: self.order_sender.clone(),
            execution_receiver: self.execution_receiver.clone(),
            pending_orders: RwLock::new(HashMap::new()),
            order_counter: std::sync::atomic::AtomicU64::new(
                self.order_counter.load(std::sync::atomic::Ordering::Relaxed)
            ),
            fills: RwLock::new(Vec::new()),
        }
    }
}

/// Main backtest engine
pub struct BacktestEngine<S: Strategy> {
    config: BacktestConfig,
    strategy: S,
    clock: Arc<VirtualClock>,
    data_feed: Box<dyn DataFeed>,
    portfolio: Arc<RwLock<Portfolio>>,
    fx_rates: Arc<RwLock<FxRateTable>>,
    execution_engine: ExecutionEngine,
    state_manager: StateManager,
    event_store: Arc<RwLock<EventStore>>,
    order_tx: Sender<Order>,
    exec_rx: Receiver<ExecutionReport>,
    strategy_ctx: StrategyContext,
    running: std::sync::atomic::AtomicBool,
    paused: std::sync::atomic::AtomicBool,
    equity_curve: RwLock<Vec<EquityPoint>>,
    trade_log: RwLock<Vec<TradeRecord>>,
    daily_returns: RwLock<Vec<DailyReturn>>,
    start_time: Instant,
    current_day: Option<chrono::NaiveDate>,
    peak_equity: f64,
}

impl<S: Strategy + Send + Sync + Clone + 'static> BacktestEngine<S> {
    /// Create a new backtest engine
    pub fn new(config: BacktestConfig, strategy: S) -> Result<Self> {
        // Create clock
        let clock = Arc::new(VirtualClock::new(config.start_time, config.end_time)?);
        clock.set_speed(config.clock_config.initial_speed)?;

        // Create data feed
        let data_feed = Self::create_data_feed(&config)?;

        // Create portfolio
        let fx_rates = Arc::new(RwLock::new(FxRateTable::new()));
        let portfolio_config = PortfolioConfig {
            base_currency: config.base_currency,
            initial_capital: config.initial_capital,
            max_leverage: config.max_leverage,
            max_position_pct: config.max_position_pct,
            enable_margin: config.enable_margin,
            margin_call_buffer_pct: config.margin_call_buffer_pct,
            ..Default::default()
        };
        let portfolio = Arc::new(RwLock::new(Portfolio::new(portfolio_config, fx_rates.clone())));

        // Create execution engine
        let (execution_engine, order_tx, exec_rx) = ExecutionEngine::new(
            config.clone(),
            portfolio.clone(),
            fx_rates.clone(),
        );

        // Create state manager
        let state_manager = StateManager::new(config.state_config.clone());

        // Create event store
        let event_store = Arc::new(RwLock::new(EventStore::new(100_000)));

        // Create strategy context
        let strategy_ctx = StrategyContext {
            portfolio: portfolio.clone(),
            clock: clock.clone(),
            data_feed: data_feed.clone_box(),
            order_sender: order_tx.clone(),
            execution_receiver: exec_rx.clone(),
            fx_rates: fx_rates.clone(),
            state: Arc::new(RwLock::new(BacktestState {
                backtest_id: config.backtest_id,
                config: BacktestConfigSnapshot {
                    start_time: config.start_time,
                    end_time: config.end_time,
                    symbols: config.symbols.clone(),
                    initial_capital: config.initial_capital,
                    base_currency: config.base_currency,
                    max_leverage: config.max_leverage,
                    commission_per_share: config.commission_per_share,
                    slippage_bps: config.slippage_bps,
                    custom: config.custom.clone(),
                },
                clock: ClockState {
                    current_time: config.start_time,
                    start_time: config.start_time,
                    end_time: config.end_time,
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
                    base_currency: config.base_currency,
                    realized_pnl: 0.0,
                    unrealized_pnl: 0.0,
                    total_fees: 0.0,
                    initial_capital: config.initial_capital,
                },
                data_feed: crate::state::DataFeedSnapshot {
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
                version: 1,
            })),
        };

        Ok(Self {
            config,
            strategy,
            clock,
            data_feed,
            portfolio,
            fx_rates,
            execution_engine,
            state_manager,
            event_store,
            order_tx,
            exec_rx,
            strategy_ctx,
            running: std::sync::atomic::AtomicBool::new(false),
            paused: std::sync::atomic::AtomicBool::new(false),
            equity_curve: RwLock::new(Vec::new()),
            trade_log: RwLock::new(Vec::new()),
            daily_returns: RwLock::new(Vec::new()),
            start_time: Instant::now(),
            current_day: None,
            peak_equity: 0.0,
        })
    }

    /// Create data feed from config
    fn create_data_feed(config: &BacktestConfig) -> Result<Box<dyn DataFeed>> {
        use crate::{BarFeed, FeedBuilder, SyntheticConfig};

        let mut builder = FeedBuilder::new()
            .symbols(config.symbols.clone())
            .time_range(config.start_time, config.end_time)
            .fill_gaps(config.data_config.fill_gaps)
            .gap_threshold(config.data_config.gap_threshold);

        if let Some(interval) = config.data_config.bar_interval {
            builder = builder.bar_interval(interval);
        }

        match config.data_config.data_source {
            crate::DataSource::Memory { bars, ticks: _ } => {
                builder = builder.from_bars(bars);
            }
            crate::DataSource::Csv { directory, filename_pattern } => {
                builder = builder.csv_source(directory, filename_pattern);
            }
            crate::DataSource::Synthetic { config: synth_config } => {
                builder = builder.synthetic(synth_config);
            }
            crate::DataSource::Parquet { .. } => {
                return Err(BacktestError::DataFeedError("Parquet not yet implemented".to_string()));
            }
        }

        let feed = builder.build_bar_feed()?;
        Ok(Box::new(feed))
    }

    /// Run the backtest
    pub fn run(&mut self) -> Result<BacktestResult> {
        info!("Starting backtest: {}", self.config.name);
        self.running.store(true, std::sync::atomic::Ordering::Relaxed);
        self.start_time = Instant::now();

        // Initialize state
        self.initialize_state()?;

        // Call strategy on_start
        self.strategy.on_start(&mut self.strategy_ctx);

        // Schedule initial events
        self.schedule_data_events()?;

        // Main event loop
        while self.clock.is_running() && !self.clock.is_complete() {
            if self.paused.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }

            // Step clock
            if let Some(event) = self.clock.step()? {
                self.handle_event(&event)?;
            }

            // Process execution reports
            self.process_execution_reports()?;

            // Check for end of day for daily returns
            self.check_daily_returns()?;

            // Record equity curve
            self.record_equity_point()?;

            // Auto-checkpoint
            self.maybe_checkpoint()?;
        }

        // Finalize
        self.finalize()?;

        // Call strategy on_end
        let result = self.build_result()?;
        self.strategy.on_end(&mut self.strategy_ctx, &result);

        self.running.store(false, std::sync::atomic::Ordering::Relaxed);
        info!("Backtest completed: {}", self.config.name);

        Ok(result)
    }

    fn initialize_state(&mut self) -> Result<()> {
        // Record backtest started event
        self.event_store.write().append(events::backtest_started(
            self.config.backtest_id,
            &self.config,
        )?);

        // Initialize state manager
        let portfolio_snapshot = self.portfolio.read().clone();
        self.state_manager.initialize(
            self.config.backtest_id,
            BacktestConfigSnapshot {
                start_time: self.config.start_time,
                end_time: self.config.end_time,
                symbols: self.config.symbols.clone(),
                initial_capital: self.config.initial_capital,
                base_currency: self.config.base_currency,
                max_leverage: self.config.max_leverage,
                commission_per_share: self.config.commission_per_share,
                slippage_bps: self.config.slippage_bps,
                custom: self.config.custom.clone(),
            },
            portfolio_snapshot,
        )?;

        // Record initial equity
        self.peak_equity = self.config.initial_capital;
        self.record_equity_point()?;

        Ok(())
    }

    fn schedule_data_events(&self) -> Result<()> {
        // Schedule bar events based on data feed
        // For simplicity, we'll process events from data feed directly in the loop
        Ok(())
    }

    fn handle_event(&mut self, event: &crate::ScheduledEvent) -> Result<()> {
        match event.event_type {
            crate::ScheduledEventType::BarUpdate => {
                // Get next bar from data feed
                if let Some(feed_event) = self.data_feed.next_event()? {
                    self.process_feed_event(&feed_event)?;
                }
            }
            crate::ScheduledEventType::TickUpdate => {
                if let Some(feed_event) = self.data_feed.next_event()? {
                    self.process_feed_event(&feed_event)?;
                }
            }
            crate::ScheduledEventType::MarginCheck => {
                self.check_margin()?;
            }
            crate::ScheduledEventType::RiskCheck => {
                self.check_risk()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn process_feed_event(&mut self, event: &FeedEvent) -> Result<()> {
        match event {
            FeedEvent::Bar(bar) => {
                // Record bar event
                self.event_store.write().append(events::bar_received(bar)?);

                // Update portfolio mark-to-market
                let mut prices = HashMap::new();
                prices.insert(bar.symbol.clone(), bar.close);
                self.portfolio.write().mark_to_market(&prices)?;

                // Call strategy
                self.strategy.on_event(event, &mut self.strategy_ctx);
            }
            FeedEvent::Tick(tick) => {
                // Update portfolio with tick
                let mut prices = HashMap::new();
                prices.insert(tick.symbol.clone(), tick.mid_price());
                self.portfolio.write().mark_to_market(&prices)?;

                // Call strategy
                self.strategy.on_event(event, &mut self.strategy_ctx);
            }
            FeedEvent::SessionStart { symbol, timestamp } => {
                debug!("Session start: {} at {}", symbol, timestamp);
            }
            FeedEvent::SessionEnd { symbol, timestamp } => {
                debug!("Session end: {} at {}", symbol, timestamp);
            }
            FeedEvent::GapDetected { symbol, expected, actual } => {
                warn!("Gap detected for {}: expected {}, actual {}", symbol, expected, actual);
            }
            _ => {}
        }
        Ok(())
    }

    fn process_execution_reports(&mut self) -> Result<()> {
        while let Ok(report) = self.exec_rx.try_recv() {
            match report.status {
                OrderStatus::Filled => {
                    for fill in &report.fills {
                        self.record_fill(fill)?;
                    }
                }
                OrderStatus::Rejected => {
                    warn!("Order {} rejected: {:?}", report.order_id, report.error);
                }
                OrderStatus::Cancelled => {
                    debug!("Order {} cancelled", report.order_id);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn record_fill(&mut self, fill: &Fill) -> Result<()> {
        // Record fill event
        self.event_store.write().append(events::order_filled(fill)?);

        // Create trade record (simplified - would track entry/exit properly)
        let trade = TradeRecord {
            trade_id: Uuid::new_v4(),
            symbol: fill.symbol.clone(),
            side: fill.side,
            quantity: fill.quantity,
            entry_price: fill.price,
            exit_price: fill.price, // Would be updated on exit
            entry_time: fill.timestamp,
            exit_time: fill.timestamp,
            pnl: 0.0,
            pnl_pct: 0.0,
            commission: fill.commission,
            slippage: fill.slippage,
            duration: chrono::TimeDelta::zero(),
        };

        self.trade_log.write().push(trade);
        Ok(())
    }

    fn check_margin(&self) -> Result<()> {
        let risk_result = self.portfolio.read().risk_check();
        if risk_result.margin_info.margin_call {
            self.event_store.write().append(StoredEvent {
                id: Uuid::new_v4(),
                timestamp: Utc::now(),
                event_type: crate::EventType::MarginCall,
                payload: serde_json::json!({"margin_info": risk_result.margin_info}),
                metadata: crate::EventMetadata::default(),
            });
        }
        Ok(())
    }

    fn check_risk(&self) -> Result<()> {
        let risk_result = self.portfolio.read().risk_check();
        if !risk_result.passed {
            for violation in &risk_result.violations {
                self.event_store.write().append(StoredEvent {
                    id: Uuid::new_v4(),
                    timestamp: Utc::now(),
                    event_type: crate::EventType::RiskViolation,
                    payload: serde_json::to_value(violation).unwrap(),
                    metadata: crate::EventMetadata::default(),
                });
            }
        }
        Ok(())
    }

    fn check_daily_returns(&mut self) -> Result<()> {
        let now = self.clock.now();
        let today = now.date_naive();

        if self.current_day != Some(today) {
            if let Some(prev_day) = self.current_day {
                // Calculate daily return for previous day
                let equity = self.portfolio.read().total_equity();
                let prev_equity = self.equity_curve.read()
                    .iter()
                    .rev()
                    .find(|p| p.timestamp.date_naive() == prev_day)
                    .map(|p| p.equity)
                    .unwrap_or(self.config.initial_capital);

                let return_pct = if prev_equity > 0.0 {
                    (equity - prev_equity) / prev_equity
                } else {
                    0.0
                };

                self.daily_returns.write().push(DailyReturn {
                    date: prev_day,
                    return_pct,
                    equity_start: prev_equity,
                    equity_end: equity,
                });
            }
            self.current_day = Some(today);
        }
        Ok(())
    }

    fn record_equity_point(&mut self) -> Result<()> {
        let portfolio = self.portfolio.read();
        let equity = portfolio.total_equity();
        let cash = portfolio.total_cash_base();
        let positions_value = equity - cash;

        let drawdown = self.peak_equity - equity;
        let drawdown_pct = if self.peak_equity > 0.0 {
            drawdown / self.peak_equity
        } else {
            0.0
        };

        if equity > self.peak_equity {
            self.peak_equity = equity;
        }

        self.equity_curve.write().push(EquityPoint {
            timestamp: self.clock.now(),
            equity,
            cash,
            positions_value,
            drawdown,
            drawdown_pct,
        });

        Ok(())
    }

    fn maybe_checkpoint(&mut self) -> Result<()> {
        let event_count = self.event_store.read().count();
        if event_count % self.config.state_config.checkpoint_interval == 0 && event_count > 0 {
            self.state_manager.create_checkpoint(CheckpointTrigger::Scheduled, "Auto checkpoint".to_string())?;
        }
        Ok(())
    }

    fn finalize(&mut self) -> Result<()> {
        // Record backtest completed event
        // (Will be added after result is built)

        // Final checkpoint
        self.state_manager.create_checkpoint(CheckpointTrigger::Shutdown, "Final checkpoint".to_string())?;

        Ok(())
    }

    fn build_result(&mut self) -> Result<BacktestResult> {
        let portfolio = self.portfolio.read();
        let equity_curve = self.equity_curve.read();
        let trade_log = self.trade_log.read();
        let daily_returns = self.daily_returns.read();

        let final_equity = portfolio.total_equity();
        let total_return = final_equity - self.config.initial_capital;
        let total_return_pct = total_return / self.config.initial_capital;

        // Calculate metrics
        let duration_ms = self.start_time.elapsed().as_millis() as u64;

        let winning_trades = trade_log.iter().filter(|t| t.pnl > 0.0).count() as u64;
        let losing_trades = trade_log.iter().filter(|t| t.pnl < 0.0).count() as u64;
        let total_trades = trade_log.len() as u64;
        let win_rate = if total_trades > 0 { winning_trades as f64 / total_trades as f64 } else { 0.0 };

        let avg_win = trade_log.iter().filter(|t| t.pnl > 0.0).map(|t| t.pnl).sum::<f64>() / winning_trades.max(1) as f64;
        let avg_loss = trade_log.iter().filter(|t| t.pnl < 0.0).map(|t| t.pnl).sum::<f64>() / losing_trades.max(1) as f64;
        let profit_factor = if avg_loss != 0.0 { avg_win / avg_loss.abs() } else { f64::INFINITY };

        let total_commission = trade_log.iter().map(|t| t.commission).sum::<f64>();
        let total_slippage = trade_log.iter().map(|t| t.slippage).sum::<f64>();
        let total_volume = trade_log.iter().map(|t| t.quantity.0 * t.entry_price.amount).sum::<f64>();

        // Max drawdown from equity curve
        let max_drawdown = equity_curve.iter().map(|p| p.drawdown).fold(0.0, f64::max);
        let max_drawdown_pct = equity_curve.iter().map(|p| p.drawdown_pct).fold(0.0, f64::max);

        // Sharpe ratio (simplified)
        let returns: Vec<f64> = daily_returns.iter().map(|d| d.return_pct).collect();
        let sharpe_ratio = if returns.len() > 1 {
            let mean = returns.iter().sum::<f64>() / returns.len() as f64;
            let std = (returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / returns.len() as f64).sqrt();
            if std > 0.0 { Some(mean / std * (252.0_f64).sqrt()) } else { None }
        } else { None };

        // Annualized return
        let days = (self.config.end_time - self.config.start_time).num_days() as f64;
        let annualized_return = if days > 0.0 {
            (1.0 + total_return_pct).powf(365.0 / days) - 1.0
        } else {
            total_return_pct
        };

        let result = BacktestResult {
            backtest_id: self.config.backtest_id,
            name: self.config.name.clone(),
            start_time: self.config.start_time,
            end_time: self.config.end_time,
            duration_ms,
            initial_capital: self.config.initial_capital,
            final_equity,
            total_return,
            total_return_pct,
            annualized_return,
            sharpe_ratio,
            sortino_ratio: None, // Would need downside deviation
            calmar_ratio: if max_drawdown > 0.0 { Some(annualized_return / max_drawdown_pct) } else { None },
            max_drawdown,
            max_drawdown_pct,
            total_trades,
            winning_trades,
            losing_trades,
            win_rate,
            avg_win,
            avg_loss,
            profit_factor,
            total_commission,
            total_slippage,
            total_volume,
            equity_curve: equity_curve.clone(),
            trade_log: trade_log.clone(),
            daily_returns: daily_returns.clone(),
            metrics: BacktestMetrics {
                total_trades,
                winning_trades,
                losing_trades,
                total_volume,
                total_commission,
                total_slippage,
                max_drawdown,
                max_drawdown_pct,
                peak_equity: self.peak_equity,
                current_equity: final_equity,
                sharpe_ratio,
                sortino_ratio: None,
                calmar_ratio: if max_drawdown > 0.0 { Some(annualized_return / max_drawdown_pct) } else { None },
                win_rate,
                avg_win,
                avg_loss,
                profit_factor,
            },
            config_snapshot: serde_json::to_value(&self.config).unwrap_or(serde_json::Value::Null),
        };

        Ok(result)
    }

    /// Pause the backtest
    pub fn pause(&self) {
        self.paused.store(true, std::sync::atomic::Ordering::Relaxed);
        self.clock.pause();
    }

    /// Resume the backtest
    pub fn resume(&self) {
        self.paused.store(false, std::sync::atomic::Ordering::Relaxed);
        self.clock.resume();
    }

    /// Stop the backtest
    pub fn stop(&self) {
        self.running.store(false, std::sync::atomic::Ordering::Relaxed);
        self.clock.stop();
    }

    /// Get current portfolio
    pub fn portfolio(&self) -> parking_lot::RwLockReadGuard<'_, Portfolio> {
        self.portfolio.read()
    }

    /// Get current equity curve
    pub fn equity_curve(&self) -> Vec<EquityPoint> {
        self.equity_curve.read().clone()
    }

    /// Get trade log
    pub fn trade_log(&self) -> Vec<TradeRecord> {
        self.trade_log.read().clone()
    }

    /// Run parameter sweep
    pub fn run_sweep(&self, sweep: ParameterSweep) -> Result<ParallelResults> {
        if let Some(parallel_config) = &self.config.parallel_config {
            let runner = ParallelRunner::new(parallel_config.clone())?;

            runner.run_sweep(sweep, |params| {
                // Create new engine with modified parameters
                let mut config = self.config.clone();
                // Apply params to config
                for (key, value) in params {
                    // Would apply parameter overrides
                }
                BacktestEngine::new(config, self.strategy.clone())
            })
        } else {
            Err(BacktestError::ConfigError("Parallel config not set".to_string()))
        }
    }

    /// Run Monte Carlo simulation
    pub fn run_monte_carlo(&self, num_paths: usize) -> Result<ParallelResults> {
        if let Some(parallel_config) = &self.config.parallel_config {
            let runner = ParallelRunner::new(parallel_config.clone())?;

            runner.run_monte_carlo(num_paths, |seed| {
                let mut config = self.config.clone();
                // Use seed for data generation
                config.data_config.data_source = match &config.data_config.data_source {
                    crate::DataSource::Synthetic { config: synth } => {
                        crate::DataSource::Synthetic { config: SyntheticConfig {
                            // Modify seed
                            ..synth.clone()
                        }}
                    }
                    other => other.clone(),
                };
                BacktestEngine::new(config, self.strategy.clone())
            })
        } else {
            Err(BacktestError::ConfigError("Parallel config not set".to_string()))
        }
    }

    /// Create replay engine
    pub fn create_replay(&self, config: ReplayConfig) -> ReplayEngine {
        ReplayEngine::new(self.event_store.clone(), config)
    }

    /// Get event store
    pub fn event_store(&self) -> Arc<RwLock<EventStore>> {
        self.event_store.clone()
    }

    /// Get state manager
    pub fn state_manager(&self) -> &StateManager {
        &self.state_manager
    }
}

// Need to add clone_box to DataFeed trait
impl DataFeed {
    fn clone_box(&self) -> Box<dyn DataFeed> {
        // This would need to be implemented per feed type
        // For now, return a placeholder
        unimplemented!("DataFeed cloning not implemented")
    }
}

// Re-export BacktestConfigSnapshot and PortfolioSnapshot from state
use crate::state::{BacktestConfigSnapshot, PortfolioSnapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OrderSide, OrderType, Quantity, Price, Symbol, Strategy, StrategyContext};
    use chrono::TimeZone;
    use std::sync::Arc;

    struct TestStrategy {
        symbol: Symbol,
        ordered: bool,
    }

    impl Strategy for TestStrategy {
        fn on_event(&mut self, event: &FeedEvent, ctx: &mut StrategyContext) {
            if !self.ordered {
                if let FeedEvent::Bar(bar) = event {
                    if bar.symbol == self.symbol {
                        let order = Order::new_market(
                            self.symbol.clone(),
                            OrderSide::Buy,
                            Quantity(100.0),
                        );
                        ctx.submit_order(order).unwrap();
                        self.ordered = true;
                    }
                }
            }
        }
    }

    #[test]
    fn test_backtest_config() {
        let config = BacktestConfig {
            backtest_id: BacktestId(1),
            name: "Test Backtest".to_string(),
            description: "Test".to_string(),
            start_time: Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap(),
            end_time: Utc.with_ymd_and_hms(2024, 1, 1, 16, 0, 0).unwrap(),
            symbols: vec!["AAPL".into()],
            initial_capital: 100_000.0,
            base_currency: crate::Currency::USD,
            commission_per_share: 0.01,
            commission_min: 1.0,
            slippage_bps: 1.0,
            max_leverage: 2.0,
            max_position_pct: 0.2,
            enable_margin: true,
            margin_call_buffer_pct: 0.1,
            data_config: DataFeedConfig {
                feed_type: "bar".to_string(),
                bar_interval: Some(chrono::TimeDelta::minutes(1)),
                include_ticks: false,
                fill_gaps: true,
                gap_threshold: chrono::TimeDelta::minutes(5),
                data_source: crate::DataSource::Synthetic { config: SyntheticConfig {
                    initial_price: 150.0,
                    volatility: 0.02,
                    drift: 0.0001,
                    volume_mean: 1_000_000.0,
                    volume_std: 200_000.0,
                    gap_probability: 0.01,
                    session_hours: (14, 21),
                }},
            },
            clock_config: ClockConfig::default(),
            state_config: StateManagerConfig::default(),
            parallel_config: None,
            custom: serde_json::Value::Null,
        };

        let strategy = TestStrategy {
            symbol: "AAPL".into(),
            ordered: false,
        };

        let engine = BacktestEngine::new(config, strategy);
        assert!(engine.is_ok());
    }
}