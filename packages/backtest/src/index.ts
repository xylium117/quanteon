/**
 * @quanteon/backtest - Event-Driven Backtesting Engine
 *
 * A comprehensive backtesting framework with:
 * - Event-driven simulation with deterministic replay
 * - L2 order book reconstruction
 * - Realistic fill models (queue position, latency, partial fills)
 * - Transaction cost models (Almgren-Chriss, Square-Root, Transient Impact)
 * - Portfolio management with P&L tracking
 * - Walk-forward validation and purged cross-validation
 */

// Types
export * from "./types";

// Event Engine
export {
  EventEngine,
  EventEngineBuilder,
  EventPriority,
} from "./eventEngine";
export type { EventHandler, ScheduledEvent } from "./eventEngine";

// Order Book
export {
  OrderBook,
  OrderBookManager,
  OrderBookBuilder,
} from "./orderBook";
export type {
  PriceLevel,
  OrderBookSnapshot,
  OrderBookTrade,
} from "./orderBook";

// Fill Model
export {
  FillModel,
  AdvancedFillModel,
  QueuePositionCalculator,
  DEFAULT_FILL_MODEL_CONFIG,
} from "./fillModel";
export type {
  FillModelConfig,
  FillResult,
  QueueModel,
  QueuePosition,
} from "./fillModel";

// Market Simulator
export {
  MarketSimulator,
  MarketSimulatorBuilder,
  DEFAULT_MARKET_SIMULATOR_CONFIG,
} from "./marketSimulator";
export type {
  MarketSimulatorConfig,
  MarketState,
  OrderSubmissionResult,
  ExecutionReport,
} from "./marketSimulator";

// Transaction Costs
export {
  TransactionCostCalculator,
  AlmgrenChrissModel,
  SquareRootModel,
  TransientImpactModel,
  CompositeTransactionCostModel,
  TransactionCostModelFactory,
  DEFAULT_COST_PARAMS,
} from "./transactionCosts";
export type {
  AlmgrenChrissParams,
  SquareRootParams,
  TransientImpactParams,
  CostModelParams,
  CostBreakdown,
  ExecutionSchedule,
} from "./transactionCosts";

// Per-Venue Calibration
export {
  VenueCostCalibrator,
  DEFAULT_CALIBRATION_CONFIG,
} from "./calibration";
export type {
  VenueObservation,
  VenueCalibratedParams,
  CalibrationConfig,
} from "./calibration";

// Multi-Asset & Multi-Venue Routing
export { MultiVenueRouter } from "./multiVenue";
export type {
  AssetClass,
  AssetSpec,
  VenueConfig,
  RoutingPolicy,
  VenueExecutionSlice,
  RoutedExecutionReport,
  ConsolidatedQuote,
} from "./multiVenue";

// Backtest Engine
export {
  BacktestEngine,
  BacktestEngineBuilder,
  PortfolioManager,
  DEFAULT_ENGINE_CONFIG,
  runBacktest,
} from "./backtestEngine";
export type { StrategyContext, BacktestEngineConfig } from "./backtestEngine";

// Validation
export {
  WalkForwardValidator,
  PurgedKFoldValidator,
  CombinatorialPurgedCV,
  ValidationFactory,
  DEFAULT_WALK_FORWARD_CONFIG,
  DEFAULT_PURGED_KFOLD_CONFIG,
  DEFAULT_COMBINATORIAL_PURGED_CV_CONFIG,
} from "./validation";
export type {
  WalkForwardConfig,
  PurgedKFoldConfig,
  CombinatorialPurgedCVConfig,
  WalkForwardResult,
  PurgedKFoldResult,
  CombinatorialPurgedCVResult,
  WalkForwardWindowResult,
  FoldResult,
} from "./validation";

// Version
export const VERSION = "0.1.0";
