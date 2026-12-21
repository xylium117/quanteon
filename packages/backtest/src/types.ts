/**
 * @quanteon/backtest - Core Types
 *
 * TypeScript port of qexec types for event-driven backtesting.
 * Mirrors the Rust qexec crate's type system.
 */

function generateUUID(): string {
  if (typeof globalThis !== "undefined" && typeof globalThis.crypto?.randomUUID === "function") {
    return globalThis.crypto.randomUUID();
  }
  return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
    const r = (Math.random() * 16) | 0;
    const v = c === "x" ? r : (r & 0x3) | 0x8;
    return v.toString(16);
  });
}

// ============================================================================
// Identifiers & Enums
// ============================================================================

/** Unique identifier for backtest runs */
export class BacktestId {
  private readonly id: string;

  constructor(id?: string) {
    this.id = id ?? generateUUID();
  }

  static new(): BacktestId {
    return new BacktestId();
  }

  toString(): string {
    return this.id;
  }

  equals(other: BacktestId): boolean {
    return this.id === other.id;
  }
}

/** Order side */
export enum Side {
  Buy = "Buy",
  Sell = "Sell",
}

/** Order type */
export type OrderType =
  | { type: "Market" }
  | { type: "Limit"; price: number }
  | { type: "Stop"; price: number }
  | { type: "StopLimit"; stopPrice: number; limitPrice: number };

/** Time in force */
export type TimeInForce =
  | { type: "Day" }
  | { type: "GTC" } // Good Till Cancelled
  | { type: "IOC" } // Immediate Or Cancel
  | { type: "FOK" } // Fill Or Kill
  | { type: "GTD"; date: Date }; // Good Till Date

/** Order status */
export enum OrderStatus {
  New = "New",
  PartiallyFilled = "PartiallyFilled",
  Filled = "Filled",
  Cancelled = "Cancelled",
  Rejected = "Rejected",
  Expired = "Expired",
}

/** Liquidity flag for fill classification */
export enum LiquidityFlag {
  Maker = "Maker",
  Taker = "Taker",
  Unknown = "Unknown",
}

/** Execution model types */
export enum ExecutionModelType {
  /** Fill at next open/close */
  NextBar = "NextBar",
  /** Fill at VWAP with slippage */
  VWAP = "VWAP",
  /** Realistic with spread, impact, latency */
  Realistic = "Realistic",
  /** Perfect execution (no costs) */
  Perfect = "Perfect",
}

/** Data frequency */
export enum DataFrequency {
  Tick = "Tick",
  Second = "Second",
  Minute = "Minute",
  Hour = "Hour",
  Daily = "Daily",
}

/** Corporate action types */
export enum CorporateActionType {
  Split = "Split",
  Dividend = "Dividend",
  Merger = "Merger",
  Spinoff = "Spinoff",
  SymbolChange = "SymbolChange",
}

// ============================================================================
// Core Data Structures
// ============================================================================

/** Order representation */
export interface Order {
  id: string;
  backtestId: BacktestId;
  symbol: string;
  side: Side;
  orderType: OrderType;
  quantity: number;
  filledQuantity: number;
  avgFillPrice: number;
  status: OrderStatus;
  timeInForce: TimeInForce;
  createdAt: Date;
  updatedAt: Date;
  strategyId?: string;
  metadata: Record<string, string>;
}

export function createMarketOrder(
  backtestId: BacktestId,
  symbol: string,
  side: Side,
  quantity: number,
  strategyId?: string,
): Order {
  const now = new Date();
  return {
    id: generateUUID(),
    backtestId,
    symbol,
    side,
    orderType: { type: "Market" },
    quantity,
    filledQuantity: 0,
    avgFillPrice: 0,
    status: OrderStatus.New,
    timeInForce: { type: "Day" },
    createdAt: now,
    updatedAt: now,
    strategyId,
    metadata: {},
  };
}

export function createLimitOrder(
  backtestId: BacktestId,
  symbol: string,
  side: Side,
  quantity: number,
  price: number,
  strategyId?: string,
): Order {
  const now = new Date();
  return {
    id: generateUUID(),
    backtestId,
    symbol,
    side,
    orderType: { type: "Limit", price },
    quantity,
    filledQuantity: 0,
    avgFillPrice: 0,
    status: OrderStatus.New,
    timeInForce: { type: "Day" },
    createdAt: now,
    updatedAt: now,
    strategyId,
    metadata: {},
  };
}

export function getRemainingQuantity(order: Order): number {
  return order.quantity - order.filledQuantity;
}

export function isOrderComplete(order: Order): boolean {
  return [
    OrderStatus.Filled,
    OrderStatus.Cancelled,
    OrderStatus.Rejected,
    OrderStatus.Expired,
  ].includes(order.status);
}

/** Fill/Execution representation */
export interface Fill {
  id: string;
  orderId: string;
  symbol: string;
  side: Side;
  quantity: number;
  price: number;
  commission: number;
  timestamp: Date;
  liquidity: LiquidityFlag;
}

/** Portfolio position */
export interface Position {
  symbol: string;
  quantity: number;
  avgCost: number;
  marketValue: number;
  unrealizedPnl: number;
  realizedPnl: number;
  lastPrice: number;
  lastUpdate: Date;
  costBasis?: number;
  currency?: string;
}

export function createPosition(symbol: string): Position {
  return {
    symbol,
    quantity: 0,
    avgCost: 0,
    marketValue: 0,
    unrealizedPnl: 0,
    realizedPnl: 0,
    lastPrice: 0,
    lastUpdate: new Date(),
  };
}

export function isLong(position: Position): boolean {
  return position.quantity > 0;
}

export function isShort(position: Position): boolean {
  return position.quantity < 0;
}

export function isFlat(position: Position): boolean {
  return Math.abs(position.quantity) < Number.EPSILON;
}

/** Portfolio state at a point in time */
export interface PortfolioState {
  timestamp: Date;
  initialCapital: number;
  cash: number;
  positions: Map<string, Position>;
  equity: number;
  totalValue: number;
  unrealizedPnl: number;
  realizedPnl: number;
  totalPnl: number;
  dailyPnl: number;
  leverage: number;
  marginUsed: number;
  marginAvailable: number;
  currency: string;
  lastUpdated: Date;
}

export function createPortfolioState(initialCash: number): PortfolioState {
  const now = new Date();
  return {
    timestamp: now,
    initialCapital: initialCash,
    cash: initialCash,
    positions: new Map(),
    equity: initialCash,
    totalValue: initialCash,
    unrealizedPnl: 0,
    realizedPnl: 0,
    totalPnl: 0,
    dailyPnl: 0,
    leverage: 0,
    marginUsed: 0,
    marginAvailable: initialCash,
    currency: "USD",
    lastUpdated: now,
  };
}

export function updatePortfolioMarketValues(
  portfolio: PortfolioState,
  prices: Map<string, number>,
): void {
  portfolio.totalValue = portfolio.cash;
  portfolio.totalPnl = 0;

  for (const [symbol, position] of portfolio.positions) {
    const price = prices.get(symbol);
    if (price !== undefined) {
      position.lastPrice = price;
      position.marketValue = position.quantity * price;
      position.unrealizedPnl = (price - position.avgCost) * position.quantity;
      portfolio.totalValue += position.marketValue;
      portfolio.totalPnl += position.unrealizedPnl + position.realizedPnl;
      position.lastUpdate = new Date();
    }
  }

  // Calculate leverage
  let grossExposure = 0;
  for (const position of portfolio.positions.values()) {
    grossExposure += Math.abs(position.marketValue);
  }
  if (portfolio.totalValue > 0) {
    portfolio.leverage = grossExposure / portfolio.totalValue;
  }
}

/** Market data event for backtesting */
export type MarketEvent =
  | {
      type: "Bar";
      symbol: string;
      timestamp: Date;
      open: number;
      high: number;
      low: number;
      close: number;
      volume: number;
    }
  | {
      type: "Tick";
      symbol: string;
      timestamp: Date;
      price: number;
      volume: number;
      side?: Side;
    }
  | {
      type: "Quote";
      symbol: string;
      timestamp: Date;
      bid: number;
      bidSize: number;
      ask: number;
      askSize: number;
    }
  | {
      type: "CorporateAction";
      symbol: string;
      timestamp: Date;
      actionType: CorporateActionType;
      ratio: number;
    };

/** Market snapshot for execution simulation */
export interface MarketSnapshot {
  timestamp: Date;
  symbol: string;
  bid?: number;
  ask?: number;
  last?: number;
  bidSize?: number;
  askSize?: number;
  volume?: number;
  open?: number;
  high?: number;
  low?: number;
  vwap?: number;
}

/** Transaction cost model configuration */
export interface TransactionCostModel {
  commissionPerShare: number;
  commissionPerContract: number;
  commissionMin: number;
  commissionMaxPct: number;
  spreadBps: number;
  marketImpactCoefficient: number;
  marketImpactExponent: number;
}

export const DEFAULT_TRANSACTION_COST_MODEL: TransactionCostModel = {
  commissionPerShare: 0.005,
  commissionPerContract: 1.0,
  commissionMin: 1.0,
  commissionMaxPct: 0.01,
  spreadBps: 10.0,
  marketImpactCoefficient: 0.1,
  marketImpactExponent: 0.5,
};

export function calculateCommission(
  model: TransactionCostModel,
  quantity: number,
  price: number,
  isFutures: boolean,
): number {
  const notional = Math.abs(quantity) * price;
  const commission = isFutures
    ? model.commissionPerContract * Math.ceil(Math.abs(quantity))
    : model.commissionPerShare * Math.abs(quantity);
  return Math.max(
    model.commissionMin,
    Math.min(commission, notional * model.commissionMaxPct),
  );
}

export function calculateSlippage(
  model: TransactionCostModel,
  order: Order,
  snapshot: MarketSnapshot,
): number {
  let midPrice: number;
  if (snapshot.bid !== undefined && snapshot.ask !== undefined) {
    midPrice = (snapshot.bid + snapshot.ask) / 2;
  } else if (snapshot.last !== undefined) {
    midPrice = snapshot.last;
  } else {
    return 0;
  }

  let spread: number;
  if (
    snapshot.bid !== undefined &&
    snapshot.ask !== undefined &&
    snapshot.ask > snapshot.bid
  ) {
    spread = snapshot.ask - snapshot.bid;
  } else {
    spread = (midPrice * model.spreadBps) / 10000;
  }

  const participationRate =
    snapshot.volume && snapshot.volume > 0
      ? order.quantity / snapshot.volume
      : 0;

  const spreadCost = spread * 0.5; // Half spread
  const impactCost =
    midPrice *
    model.marketImpactCoefficient *
    Math.pow(participationRate, model.marketImpactExponent);

  const sideMultiplier = order.side === Side.Buy ? 1 : -1;
  return sideMultiplier * (spreadCost + impactCost);
}

/** Backtest configuration */
export interface BacktestConfig {
  id?: string;
  name?: string;
  startDate: Date;
  endDate: Date;
  initialCapital: number;
  baseCurrency: string;
  symbols: string[];
  benchmarkSymbol?: string;
  executionModel: ExecutionModelType;
  transactionCosts: TransactionCostModel;
  dataFrequency: DataFrequency;
  frequency?: DataFrequency | string;
  maxEvents?: number;
  warmupPeriod?: number; // milliseconds
  maxLeverage: number;
  marginRequirement: number;
  interestRate: number;
  borrowRate: number;
  enableShorting: boolean;
  positionLimitPct: number;
  sectorLimitPct: number;
  turnoverLimitPct: number;
  /** Optional date intervals excluded from evaluation (used by Purged K-Fold & CPCV, D29) */
  excludedIntervals?: Array<{ startDate: Date; endDate: Date }>;
}

export const DEFAULT_BACKTEST_CONFIG: BacktestConfig = {
  startDate: new Date(Date.now() - 365 * 24 * 60 * 60 * 1000),
  endDate: new Date(),
  initialCapital: 1_000_000,
  baseCurrency: "USD",
  symbols: [],
  benchmarkSymbol: undefined,
  executionModel: ExecutionModelType.Realistic,
  transactionCosts: DEFAULT_TRANSACTION_COST_MODEL,
  dataFrequency: DataFrequency.Daily,
  maxEvents: 1_000_000,
  warmupPeriod: undefined,
  maxLeverage: 1.0,
  marginRequirement: 0.5,
  interestRate: 0.02,
  borrowRate: 0.04,
  enableShorting: false,
  positionLimitPct: 1.0,
  sectorLimitPct: 1.0,
  turnoverLimitPct: 1.0,
};

/** Strategy interface for backtesting */
export interface Strategy {
  id?: string;
  name: string | (() => string);
  parameters?: Record<string, number> | (() => Record<string, number>);
  // Event-driven context lifecycle
  initialize?(context: any): Promise<void> | void;
  onData?(event: MarketEvent, context: any): Promise<void> | void;
  onFill?(fill: Fill, contextOrPortfolio: any): Promise<void> | void;
  finalize?(context: any): Promise<void> | void;
  // Direct callback lifecycle
  onStart?(config: BacktestConfig, portfolio: PortfolioState): void;
  onBar?(bar: MarketEvent, portfolio: PortfolioState): Order[];
  onTick?(tick: MarketEvent, portfolio: PortfolioState): Order[];
  onEnd?(portfolio: PortfolioState): BacktestResult;
}

// ============================================================================
// Results Types
// ============================================================================

/** Aggregated backtest performance metrics */
export interface BacktestMetrics {
  totalReturn: number;
  annualizedReturn: number;
  sharpeRatio: number;
  sortinoRatio: number;
  calmarRatio: number;
  maxDrawdown: number;
  volatility: number;
  winRate: number;
  profitFactor: number;
  avgTradeReturn: number;
  maxConsecutiveWins: number;
  maxConsecutiveLosses: number;
  totalTrades: number;
  winningTrades: number;
  losingTrades: number;
  avgWin: number;
  avgLoss: number;
  avgHoldTime: number;
  turnover: number;
  benchmarkComparison?: BenchmarkComparison;
}

/** Backtest results */
export interface BacktestResult {
  backtestId: BacktestId;
  config: BacktestConfig;
  startTime: Date;
  endTime: Date;
  duration?: number;
  totalReturn: number;
  annualizedReturn: number;
  volatility: number;
  sharpeRatio: number;
  sortinoRatio: number;
  calmarRatio: number;
  maxDrawdown: number;
  maxDrawdownDuration: number; // milliseconds
  totalTrades: number;
  winningTrades: number;
  losingTrades: number;
  winRate: number;
  avgWin: number;
  avgLoss: number;
  profitFactor: number;
  expectancy: number;
  totalCommission: number;
  totalSlippage: number;
  totalTurnover: number;
  equityCurve: EquityPoint[];
  drawdownCurve: DrawdownPoint[];
  monthlyReturns: Record<string, number>;
  yearlyReturns: Record<string, number>;
  rollingSharpe: RollingMetric[];
  rollingVolatility: RollingMetric[];
  rollingMetrics?: RollingMetric[];
  benchmarkComparison?: BenchmarkComparison;
  positionsHistory: PortfolioSnapshot[];
  tradeLog: TradeRecord[];
  trades?: TradeRecord[];
  portfolioSnapshots?: PortfolioSnapshot[];
  metrics: BacktestMetrics;
}

/** Equity curve point */
export interface EquityPoint {
  timestamp: Date;
  equity: number;
  cash: number;
  positionsValue: number;
  leverage: number;
  drawdown?: number;
  benchmark?: number;
}

/** Drawdown point */
export interface DrawdownPoint {
  timestamp: Date;
  drawdown: number;
  peak: number;
  valley: number;
  duration: number; // milliseconds
}

/** Rolling metric point */
export interface RollingMetric {
  timestamp: Date;
  value: number;
  window: number; // milliseconds
}

/** Benchmark comparison */
export interface BenchmarkComparison {
  benchmarkReturn: number;
  alpha: number;
  beta: number;
  informationRatio: number;
  trackingError: number;
  correlation: number;
  upCapture: number;
  downCapture: number;
}

/** Portfolio snapshot for history */
export interface PortfolioSnapshot {
  timestamp: Date;
  positions: Map<string, Position>;
  cash: number;
  totalValue: number;
}

/** Individual trade record */
export interface TradeRecord {
  tradeId: string;
  symbol: string;
  side: Side;
  entryTime: Date;
  entryPrice: number;
  exitTime?: Date;
  exitPrice?: number;
  quantity: number;
  pnl: number;
  commission: number;
  slippage: number;
  fees?: number;
  duration?: number; // milliseconds
  returnPct: number;
  mae: number; // Maximum Adverse Excursion
  mfe: number; // Maximum Favorable Excursion
  strategyId?: string;
}

export function isTradeClosed(trade: TradeRecord): boolean {
  return trade.exitTime !== undefined;
}

export function isLongTrade(trade: TradeRecord): boolean {
  return trade.side === Side.Buy;
}
