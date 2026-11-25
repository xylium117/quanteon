//! Quanteon Backtest Engine
//!
//! Event-driven backtest engine with execution models, portfolio management,
//! checkpointing, deterministic replay, and parallel execution capabilities.

pub mod engine;

pub use engine::{
    // Core types
    BacktestId,
    Symbol,
    Currency,
    Price,
    Quantity,
    FxRate,
    FxRateTable,
    Order,
    OrderSide,
    OrderType,
    OrderStatus,
    TimeInForce,
    Fill,
    ExecutionReport,
    Bar,
    Tick,
    FeedEvent,
    ScheduledEvent,
    ScheduledEventType,
    BacktestError,
    Result,

    // Strategy
    Strategy,
    StrategyContext,

    // Clock
    VirtualClock,
    ClockConfig,
    ClockState,

    // Data Feed
    DataFeed,
    BarFeed,
    TickFeed,
    MultiFeed,
    FeedConfig,
    FeedBuilder,
    FeedStats,
    DataSource,
    SyntheticConfig,

    // Portfolio
    Portfolio,
    PortfolioConfig,
    Position,
    MarginRequirement,
    MarginInfo,
    SymbolMarginInfo,
    RiskCheckResult,
    RiskViolation,
    RiskViolationType,
    ViolationSeverity,
    MarginCheckResult,

    // Engine
    BacktestEngine,
    BacktestConfig,
    BacktestResult,
    BacktestConfigSnapshot,
    EquityPoint,
    TradeRecord,
    DailyReturn,
    DataFeedConfig,
    ParallelConfig,

    // State
    BacktestState,
    StateSnapshot,
    Checkpoint,
    CheckpointTrigger,
    CheckpointMetadata,
    StateManager,
    StateManagerConfig,
    PortfolioSnapshot,
    PositionSnapshot,
    DataFeedSnapshot,
    BacktestMetrics,
    StoredEvent,
    EventType,
    EventMetadata,

    // Parallel
    ParallelRunner,
    ParallelConfig,
    ParameterSweep,
    ParameterRange,
    ParameterCombination,
    ParallelRunResult,
    ParallelResults,
    SweepSummaryStats,
    SweepSamplingMethod,
    RandomDistribution,
    distributed::{WorkerNode, WorkerStatus, DistributedTask, TaskType, TaskQueue},

    // Replay
    ReplayEngine,
    ReplayConfig,
    ReplaySession,
    ReplayStatus,
    VerificationResult,
    ReplayStats,
    EventStore,
    ExportFormat,
    events,
};

/// Prelude for convenient imports
pub mod prelude {
    pub use crate::engine::{
        BacktestEngine,
        BacktestConfig,
        BacktestResult,
        BacktestId,
        Symbol,
        Currency,
        Price,
        Quantity,
        Order,
        OrderSide,
        OrderType,
        TimeInForce,
        Fill,
        Bar,
        Tick,
        FeedEvent,
        Strategy,
        StrategyContext,
        Portfolio,
        PortfolioConfig,
        Position,
        VirtualClock,
        ClockConfig,
        DataFeed,
        BarFeed,
        FeedBuilder,
        BacktestError,
        Result,
        StateManager,
        StateManagerConfig,
        Checkpoint,
        ParallelRunner,
        ParallelConfig,
        ParameterSweep,
        ReplayEngine,
        ReplayConfig,
        EventStore,
    };
}

#[cfg(test)]
mod tests {
    use super::prelude::*;

    #[test]
    fn test_prelude_imports() {
        // Verify all prelude items are accessible
        let _ = BacktestId(1);
        let _ = Symbol::new("AAPL");
        let _ = Currency::USD;
        let _ = Price::new(100.0, Currency::USD);
        let _ = Quantity(10.0);
        let _ = OrderSide::Buy;
        let _ = OrderType::Market;
        let _ = TimeInForce::Day;
    }
}