/**
 * @quanteon/backtest - Backtest Engine
 *
 * Main backtesting engine integrating all components.
 */

import {
  BacktestId,
  BacktestMetrics,
  Strategy,
  BacktestConfig,
  BacktestResult,
  PortfolioState,
  Position,
  Order,
  Fill,
  MarketEvent,
  MarketSnapshot,
  EquityPoint,
  DrawdownPoint,
  RollingMetric,
  BenchmarkComparison,
  TradeRecord,
  PortfolioSnapshot,
  Side,
  OrderType,
  OrderStatus,
  TimeInForce,
  TransactionCostModel,
  DataFrequency,
  CorporateActionType,
  createPortfolioState,
} from "./types";
import { EventEngine, EventEngineBuilder, EventPriority } from "./eventEngine";
import { OrderBook, OrderBookManager, OrderBookSnapshot } from "./orderBook";
import { FillModel, FillModelConfig, FillResult } from "./fillModel";
import {
  MarketSimulator,
  MarketSimulatorConfig,
  MarketSimulatorBuilder,
  ExecutionReport,
} from "./marketSimulator";
import {
  CompositeTransactionCostModel,
  CostBreakdown,
  AlmgrenChrissModel,
  SquareRootModel,
  TransientImpactModel,
  TransactionCostModelFactory,
} from "./transactionCosts";

/** Backtest engine configuration */
export interface BacktestEngineConfig {
  /** Backtest configuration */
  backtestConfig: BacktestConfig;
  /** Market simulator configuration */
  marketSimulator: Partial<MarketSimulatorConfig>;
  /** Fill model configuration */
  fillModel: Partial<FillModelConfig>;
  /** Transaction cost model */
  transactionCostModel?: CompositeTransactionCostModel;
  /** Optional pre-loaded historical market events */
  marketData?: MarketEvent[];
  /** Optional symbol -> sector mapping for sector limit enforcement */
  sectorMap?: Record<string, string>;
  /** Enable detailed logging */
  verbose: boolean;
  /** Progress callback */
  onProgress?: (progress: number, message: string) => void;
  /** Event callback */
  onEvent?: (event: MarketEvent) => void;
}

/** Default engine config */
export const DEFAULT_ENGINE_CONFIG: Partial<BacktestEngineConfig> = {
  verbose: false,
};

/** Strategy context provided to strategy */
export interface StrategyContext {
  /** Current timestamp */
  timestamp: Date;
  /** Current market snapshots */
  snapshots: Map<string, MarketSnapshot>;
  /** Current portfolio state */
  portfolio: PortfolioState;
  /** Place order */
  placeOrder: (order: Order) => string;
  /** Cancel order */
  cancelOrder: (orderId: string) => boolean;
  /** Get order */
  getOrder: (orderId: string) => Order | undefined;
  /** Get position */
  getPosition: (symbol: string) => Position | undefined;
  /** Get equity */
  getEquity: () => number;
  /** Get cash */
  getCash: () => number;
  /** Log message */
  log: (message: string) => void;
}

/** Portfolio manager for backtest */
export class PortfolioManager {
  private portfolio: PortfolioState;
  private initialCash: number;
  private tradeRecords: TradeRecord[] = [];
  private transactionCostModel: CompositeTransactionCostModel;

  constructor(initialCash: number, costModel?: CompositeTransactionCostModel) {
    this.initialCash = initialCash;
    this.transactionCostModel =
      costModel ?? TransactionCostModelFactory.createDefault();
    this.portfolio = createPortfolioState(initialCash);
  }

  /** Initialize with starting positions */
  initialize(positions: Map<string, Position> = new Map()): void {
    this.portfolio.positions = new Map(positions);
    this.recalculateEquity(new Map());
  }

  /** Update portfolio with fill */
  updateWithFill(fill: Fill, snapshot: MarketSnapshot): CostBreakdown {
    const position =
      this.portfolio.positions.get(fill.symbol) ??
      this.createPosition(fill.symbol);
    const order = this.createOrderFromFill(fill);

    // Calculate transaction costs
    const costs = this.transactionCostModel.calculateFillCost(
      fill,
      order,
      snapshot,
    );
    const totalCost = costs.totalCost;

    // Update position
    const fillValue = fill.price * fill.quantity;
    const signedQty = fill.side === Side.Buy ? fill.quantity : -fill.quantity;
    const realizedPnl = this.calculateRealizedPnl(position, fill);

    position.quantity += signedQty;
    position.avgCost = this.calculateAveragePrice(position, fill);
    position.lastPrice = snapshot.last ?? fill.price;
    position.marketValue = position.quantity * position.lastPrice;
    position.unrealizedPnl =
      position.marketValue - position.quantity * position.avgCost;
    position.realizedPnl += realizedPnl;
    position.lastUpdate = fill.timestamp;

    if (Math.abs(position.quantity) < 1e-10) {
      this.portfolio.positions.delete(fill.symbol);
    } else {
      this.portfolio.positions.set(fill.symbol, position);
    }

    this.portfolio.realizedPnl += realizedPnl;

    // Update cash
    const cashFlow = fill.side === Side.Buy ? -fillValue : fillValue;
    this.portfolio.cash += cashFlow - totalCost;

    // Recalculate equity
    this.recalculateEquity(new Map([[fill.symbol, snapshot]]));

    // Record trade
    this.recordTrade(fill, costs, realizedPnl);

    return costs;
  }

  /** Update portfolio with market snapshot */
  updateWithSnapshot(snapshot: MarketSnapshot): void {
    const position = this.portfolio.positions.get(snapshot.symbol);
    if (position && snapshot.last !== undefined) {
      position.lastPrice = snapshot.last;
      position.marketValue = position.quantity * snapshot.last;
      position.unrealizedPnl =
        position.marketValue - position.quantity * position.avgCost;
      position.lastUpdate = snapshot.timestamp;
    }
    this.recalculateEquity(new Map([[snapshot.symbol, snapshot]]));
  }

  /** Recalculate portfolio equity */
  private recalculateEquity(snapshots: Map<string, MarketSnapshot>): void {
    let totalPositionValue = 0;
    let totalUnrealizedPnl = 0;

    for (const [symbol, position] of this.portfolio.positions) {
      const snapshot = snapshots.get(symbol);
      const price = snapshot?.last ?? position.avgCost;
      position.lastPrice = price;
      position.marketValue = position.quantity * price;
      position.unrealizedPnl =
        position.marketValue - position.quantity * position.avgCost;
      totalPositionValue += position.marketValue;
      totalUnrealizedPnl += position.unrealizedPnl;
    }

    this.portfolio.equity = this.portfolio.cash + totalPositionValue;
    this.portfolio.unrealizedPnl = totalUnrealizedPnl;
    this.portfolio.totalPnl =
      this.portfolio.realizedPnl + totalUnrealizedPnl;
    this.portfolio.totalValue = this.portfolio.equity;
    this.portfolio.leverage =
      this.portfolio.equity > 0
        ? Math.abs(totalPositionValue) / this.portfolio.equity
        : 0;
    this.portfolio.marginUsed = Math.abs(totalPositionValue);
    this.portfolio.marginAvailable = this.portfolio.equity;
    this.portfolio.lastUpdated = new Date();
    this.portfolio.timestamp = this.portfolio.lastUpdated;
  }

  /** Create position from fill */
  private createPosition(symbol: string): Position {
    return {
      symbol,
      quantity: 0,
      avgCost: 0,
      marketValue: 0,
      unrealizedPnl: 0,
      realizedPnl: 0,
      lastPrice: 0,
      lastUpdate: new Date(),
      costBasis: 0,
      currency: "USD",
    };
  }

  /** Create order from fill for cost calculation */
  private createOrderFromFill(fill: Fill): Order {
    return {
      id: fill.orderId,
      backtestId: BacktestId.new(),
      symbol: fill.symbol,
      side: fill.side,
      quantity: fill.quantity,
      filledQuantity: fill.quantity,
      orderType: { type: "Market" },
      timeInForce: { type: "Day" },
      status: OrderStatus.Filled,
      avgFillPrice: fill.price,
      createdAt: fill.timestamp,
      updatedAt: fill.timestamp,
      strategyId: "backtest",
      metadata: {},
    };
  }

  /** Calculate average price after fill */
  private calculateAveragePrice(position: Position, fill: Fill): number {
    const prevQty =
      position.quantity -
      (fill.side === Side.Buy ? fill.quantity : -fill.quantity);
    const prevValue = prevQty * position.avgCost;
    const fillValue = fill.price * fill.quantity;
    const newQty = position.quantity;
    return newQty !== 0
      ? (prevValue + (fill.side === Side.Buy ? fillValue : -fillValue)) / newQty
      : fill.price;
  }

  /** Calculate realized PnL from fill */
  private calculateRealizedPnl(position: Position, fill: Fill): number {
    if (fill.side === Side.Sell && position.quantity > 0) {
      // Closing long position
      const closedQty = Math.min(fill.quantity, position.quantity);
      return closedQty * (fill.price - position.avgCost);
    } else if (fill.side === Side.Buy && position.quantity < 0) {
      // Closing short position
      const closedQty = Math.min(fill.quantity, -position.quantity);
      return closedQty * (position.avgCost - fill.price);
    }
    return 0;
  }

  /** Record trade */
  private recordTrade(
    fill: Fill,
    costs: CostBreakdown,
    realizedPnl: number,
  ): void {
    const notional = fill.price * fill.quantity;
    const record: TradeRecord = {
      tradeId: fill.id,
      symbol: fill.symbol,
      side: fill.side,
      entryTime: fill.timestamp,
      entryPrice: fill.price,
      quantity: fill.quantity,
      pnl: realizedPnl,
      commission: costs.commission,
      slippage: fill.quantity > 0 ? costs.spreadCost / fill.quantity : 0,
      fees: costs.exchangeFees + costs.secFees + costs.finraFees,
      returnPct: notional > 0 ? realizedPnl / notional : 0,
      mae: 0,
      mfe: 0,
      strategyId: "backtest",
    };
    this.tradeRecords.push(record);
  }

  /** Get portfolio state */
  getPortfolio(): PortfolioState {
    return { ...this.portfolio, positions: new Map(this.portfolio.positions) };
  }

  /** Get position */
  getPosition(symbol: string): Position | undefined {
    return this.portfolio.positions.get(symbol);
  }

  /** Get cash */
  getCash(): number {
    return this.portfolio.cash;
  }

  /** Get equity */
  getEquity(): number {
    return this.portfolio.equity;
  }

  /** Get trade records */
  getTradeRecords(): TradeRecord[] {
    return [...this.tradeRecords];
  }

  /** Get transaction cost model */
  getCostModel(): CompositeTransactionCostModel {
    return this.transactionCostModel;
  }

  /** Apply corporate action (split or dividend) to portfolio */
  applyCorporateAction(
    symbol: string,
    actionType: CorporateActionType,
    ratio: number,
    timestamp: Date,
  ): void {
    const position = this.portfolio.positions.get(symbol);
    if (!position || ratio <= 0) return;

    if (actionType === CorporateActionType.Split) {
      position.quantity *= ratio;
      position.avgCost /= ratio;
      position.lastPrice /= ratio;
      position.lastUpdate = timestamp;
    } else if (actionType === CorporateActionType.Dividend) {
      // ratio represents dividend per share
      const cashDividend = position.quantity * ratio;
      this.portfolio.cash += cashDividend;
      this.portfolio.realizedPnl += cashDividend;
      this.portfolio.totalPnl += cashDividend;
      this.recalculateEquity(new Map());
    }
  }

  /** Validate an order against portfolio-level risk constraints */
  checkOrderConstraints(
    order: Order,
    estimatedPrice: number,
    config: BacktestConfig,
    sectorMap?: Record<string, string>,
  ): { allowed: boolean; reason?: string } {
    const equity = this.portfolio.equity;
    if (equity <= 0) {
      return { allowed: false, reason: "Insufficient portfolio equity" };
    }

    const currentPos = this.portfolio.positions.get(order.symbol);
    const currentQty = currentPos?.quantity ?? 0;
    const signedOrderQty =
      order.side === Side.Buy ? order.quantity : -order.quantity;
    const projectedQty = currentQty + signedOrderQty;

    // 1. Shorting check
    if (!config.enableShorting && projectedQty < -1e-10) {
      return {
        allowed: false,
        reason: `Shorting disabled for ${order.symbol}`,
      };
    }

    // 2. Single-position concentration limit
    const projectedNotional = Math.abs(projectedQty * estimatedPrice);
    if (
      config.positionLimitPct > 0 &&
      config.positionLimitPct < 1.0 &&
      projectedNotional > config.positionLimitPct * equity
    ) {
      return {
        allowed: false,
        reason: `Position limit exceeded for ${order.symbol}`,
      };
    }

    // 3. Gross leverage limit
    let grossExposure = projectedNotional;
    for (const [sym, pos] of this.portfolio.positions) {
      if (sym !== order.symbol) {
        grossExposure += Math.abs(pos.marketValue);
      }
    }
    if (config.maxLeverage > 0 && grossExposure / equity > config.maxLeverage) {
      return {
        allowed: false,
        reason: `Max leverage ${config.maxLeverage}x exceeded`,
      };
    }

    // 4. Sector concentration limit
    if (sectorMap && config.sectorLimitPct > 0 && config.sectorLimitPct < 1.0) {
      const targetSector = sectorMap[order.symbol];
      if (targetSector) {
        let sectorExposure = projectedNotional;
        for (const [sym, pos] of this.portfolio.positions) {
          if (sym !== order.symbol && sectorMap[sym] === targetSector) {
            sectorExposure += Math.abs(pos.marketValue);
          }
        }
        if (sectorExposure > config.sectorLimitPct * equity) {
          return {
            allowed: false,
            reason: `Sector limit exceeded for ${targetSector}`,
          };
        }
      }
    }

    return { allowed: true };
  }
}

/**
 * Main Backtest Engine
 */
export class BacktestEngine {
  private config: BacktestEngineConfig;
  private eventEngine: EventEngine;
  private marketSimulator: MarketSimulator;
  private portfolioManager: PortfolioManager;
  private strategy: Strategy | null = null;
  private strategyContext: StrategyContext | null = null;

  // Results
  private equityCurve: EquityPoint[] = [];
  private drawdownCurve: DrawdownPoint[] = [];
  private rollingMetrics: RollingMetric[] = [];
  private portfolioSnapshots: PortfolioSnapshot[] = [];
  private allFills: Fill[] = [];
  private allOrders: Order[] = [];
  private allExecutionReports: ExecutionReport[] = [];
  private processedReportCount: number = 0;
  private allEvents: MarketEvent[] = [];
  private customMarketData: MarketEvent[] = [];
  private peakEquity: number = 0;
  private startTime: Date = new Date();
  private endTime: Date = new Date();

  constructor(config: BacktestEngineConfig) {
    this.config = {
      ...DEFAULT_ENGINE_CONFIG,
      ...config,
    } as BacktestEngineConfig;

    // Initialize components
    this.marketSimulator = new MarketSimulatorBuilder()
      .withFillModel(this.config.fillModel)
      .withOrderBook(this.config.marketSimulator.useOrderBook ?? true)
      .withSlippage(
        this.config.marketSimulator.enableSlippage ?? true,
        this.config.marketSimulator.baseSlippageBps ?? 1.0,
        this.config.marketSimulator.slippageVolatility ?? 0.5,
      )
      .withMarketHours(
        this.config.marketSimulator.marketHours?.open ?? "09:30",
        this.config.marketSimulator.marketHours?.close ?? "16:00",
        this.config.marketSimulator.marketHours?.timezone ?? "America/New_York",
      )
      .withExtendedHours(this.config.marketSimulator.extendedHours ?? false)
      .withSeed(this.config.marketSimulator.seed ?? 42)
      .build();

    this.portfolioManager = new PortfolioManager(
      this.config.backtestConfig.initialCapital,
      this.config.transactionCostModel,
    );

    this.eventEngine = new EventEngineBuilder()
      .withMaxEvents(this.config.backtestConfig.maxEvents ?? 1000000)
      .withDeterministic(true)
      .withTimestamp(this.config.backtestConfig.startDate)
      .build();
  }

  /** Set strategy to backtest */
  setStrategy(strategy: Strategy): void {
    this.strategy = strategy;
  }

  /** Pre-load historical market events for replay */
  addMarketEvents(events: MarketEvent[]): void {
    this.customMarketData.push(...events);
  }

  /** Run backtest */
  async run(): Promise<BacktestResult> {
    this.startTime = new Date();
    this.peakEquity = this.config.backtestConfig.initialCapital;

    // Initialize market simulator
    const symbols = this.config.backtestConfig.symbols;
    const initialPrices = new Map<string, number>();
    // Would load initial prices from data source
    for (const symbol of symbols) {
      initialPrices.set(symbol, 100); // Placeholder
    }
    this.marketSimulator.initialize(
      symbols,
      initialPrices,
      this.config.backtestConfig.startDate,
    );
    this.portfolioManager.initialize();

    // Initialize strategy context
    this.strategyContext = this.createStrategyContext();
    if (this.strategy && this.strategy.initialize) {
      await this.strategy.initialize(this.strategyContext);
    }

    // Load market data events
    await this.loadMarketData();

    // Run event loop
    await this.runEventLoop();

    // Finalize
    this.endTime = new Date();
    if (this.strategy && this.strategy.finalize) {
      await this.strategy.finalize(this.strategyContext);
    }

    return this.generateResult();
  }

  /** Create strategy context */
  private createStrategyContext(): StrategyContext {
    return {
      timestamp: this.config.backtestConfig.startDate,
      snapshots: this.marketSimulator.getAllSnapshots(),
      portfolio: this.portfolioManager.getPortfolio(),
      placeOrder: (order: Order) => {
        const snapshot = this.marketSimulator.getSnapshot(order.symbol);
        const estPrice =
          snapshot?.last ??
          (order.orderType.type === "Limit" ? order.orderType.price : 0);
        if (estPrice > 0) {
          const check = this.portfolioManager.checkOrderConstraints(
            order,
            estPrice,
            this.config.backtestConfig,
            this.config.sectorMap,
          );
          if (!check.allowed) {
            order.status = OrderStatus.Rejected;
            this.allOrders.push(order);
            return order.id;
          }
        }
        this.marketSimulator.submitOrder(order);
        this.allOrders.push(order);
        return order.id;
      },
      cancelOrder: (orderId: string) =>
        this.marketSimulator.cancelOrder(orderId),
      getOrder: (orderId: string) => this.marketSimulator.getOrder(orderId),
      getPosition: (symbol: string) =>
        this.portfolioManager.getPosition(symbol),
      getEquity: () => this.portfolioManager.getEquity(),
      getCash: () => this.portfolioManager.getCash(),
      log: (message: string) => {
        if (this.config.verbose) {
          console.log(
            `[${this.strategyContext?.timestamp.toISOString()}] ${message}`,
          );
        }
      },
    };
  }

  /** Load market data events into event engine */
  private async loadMarketData(): Promise<void> {
    const provided = [
      ...(this.config.marketData ?? []),
      ...this.customMarketData,
    ];
    if (provided.length > 0) {
      for (const event of provided) {
        this.eventEngine.scheduleEvent(event);
      }
      this.config.onProgress?.(10, "Market data loaded");
      return;
    }

    // Generate synthetic events if no historical market data was provided
    // Load market data events into event engine
    const freq =
      (this.config.backtestConfig.frequency ??
        this.config.backtestConfig.dataFrequency) ||
      DataFrequency.Daily;
    const freqStr = String(freq).toLowerCase();
    const { startDate, endDate, symbols } = this.config.backtestConfig;

    const current = new Date(startDate);

    while (current <= endDate) {
      for (const symbol of symbols) {
        // Generate price event
        const event: MarketEvent = {
          type: "Tick",
          symbol,
          timestamp: new Date(current),
          price: 100 + Math.random() * 10,
          volume: 100 + Math.floor(Math.random() * 1000),
        };
        this.eventEngine.scheduleEvent(event);
      }

      // Increment by frequency
      current.setMinutes(
        current.getMinutes() +
          (freqStr === "tick" ? 1 : freqStr === "minute" ? 1 : 60),
      );
    }

    this.config.onProgress?.(10, "Market data loaded");
  }

  /** Run main event loop */
  private async runEventLoop(): Promise<void> {
    let eventCount = 0;
    const totalEvents = this.eventEngine.getEventCount();
    let lastProgress = 0;

    const excluded = this.config.backtestConfig.excludedIntervals;
    const isExcluded = (ts: Date): boolean => {
      if (!excluded || excluded.length === 0) return false;
      const ms = ts.getTime();
      for (let i = 0; i < excluded.length; i++) {
        const iv = excluded[i]!;
        if (ms >= iv.startDate.getTime() && ms <= iv.endDate.getTime()) {
          return true;
        }
      }
      return false;
    };

    while (this.eventEngine.hasEvents()) {
      const event = this.eventEngine.nextEvent();
      if (!event) break;
      if (isExcluded(event.timestamp)) continue;

      this.allEvents.push(event);
      this.strategyContext!.timestamp = event.timestamp;

      // Update market simulator or apply corporate action
      if (event.type === "CorporateAction") {
        this.portfolioManager.applyCorporateAction(
          event.symbol,
          event.actionType,
          event.ratio,
          event.timestamp,
        );
      } else {
        this.marketSimulator.processEvent(event);
      }

      // Update portfolio with new snapshot
      const snapshot = this.marketSimulator.getSnapshot(event.symbol);
      if (snapshot) {
        this.portfolioManager.updateWithSnapshot(snapshot);
      }

      // Call strategy onData
      if (this.strategy && this.strategy.onData) {
        await this.strategy.onData(event, this.strategyContext!);
      }

      // Record equity curve
      this.recordEquityPoint(event.timestamp);

      // Update progress
      eventCount++;
      const progress = Math.min(
        90,
        Math.floor((eventCount / Math.max(1, totalEvents)) * 90),
      );
      if (progress - lastProgress >= 5) {
        this.config.onProgress?.(
          progress,
          `Processing event ${eventCount}/${totalEvents}`,
        );
        lastProgress = progress;
      }

      // Check for strategy orders
      await this.processStrategyOrders();
    }

    this.config.onProgress?.(95, "Event loop complete");
  }

  /** Process any orders placed by strategy */
  private async processStrategyOrders(): Promise<void> {
    const reports = this.marketSimulator.getExecutionReports();
    for (let i = this.processedReportCount; i < reports.length; i++) {
      const report = reports[i]!;
      this.allExecutionReports.push(report);
      for (const fill of report.fills) {
        this.allFills.push(fill);
        const snapshot = this.marketSimulator.getSnapshot(fill.symbol);
        if (snapshot) {
          this.portfolioManager.updateWithFill(fill, snapshot);
        }
        if (this.strategy && this.strategy.onFill) {
          await this.strategy.onFill(fill, this.strategyContext!);
        }
      }
    }
    this.processedReportCount = reports.length;
  }

  /** Record equity point */
  private recordEquityPoint(timestamp: Date): void {
    const portfolio = this.portfolioManager.getPortfolio();
    const equity = portfolio.equity;
    const drawdown =
      this.peakEquity > 0 ? (this.peakEquity - equity) / this.peakEquity : 0;

    if (equity > this.peakEquity) {
      this.peakEquity = equity;
    }

    this.equityCurve.push({
      timestamp,
      equity,
      cash: portfolio.cash,
      positionsValue: equity - portfolio.cash,
      leverage: portfolio.leverage,
      drawdown,
      benchmark: undefined, // Would be set if benchmark provided
    });

    if (drawdown > 0) {
      this.drawdownCurve.push({
        timestamp,
        drawdown,
        peak: this.peakEquity,
        valley: equity,
        duration: 0, // Would calculate properly
      });
    }
  }

  /** Generate final backtest result */
  private generateResult(): BacktestResult {
    const equityCurve = this.equityCurve;
    const finalEquity =
      equityCurve[equityCurve.length - 1]?.equity ??
      this.config.backtestConfig.initialCapital;
    const totalReturn =
      (finalEquity - this.config.backtestConfig.initialCapital) /
      this.config.backtestConfig.initialCapital;

    // Calculate metrics
    const returns = this.calculateReturns(equityCurve);
    const annualizedReturn = this.annualizeReturn(
      totalReturn,
      this.config.backtestConfig.startDate,
      this.config.backtestConfig.endDate,
    );
    const sharpeRatio = this.calculateSharpe(returns);
    const sortinoRatio = this.calculateSortino(returns);
    const maxDrawdown = Math.max(
      ...this.drawdownCurve.map((d) => d.drawdown),
      0,
    );
    const calmarRatio = maxDrawdown > 0 ? totalReturn / maxDrawdown : 0;
    const volatility = this.calculateVolatility(returns);
    const winRate = this.calculateWinRate();
    const profitFactor = this.calculateProfitFactor();
    const tradeRecords = this.portfolioManager.getTradeRecords();
    const winningTrades = tradeRecords.filter((t) => t.pnl > 0).length;
    const losingTrades = tradeRecords.filter((t) => t.pnl < 0).length;
    const avgWin = this.calculateAvgWin();
    const avgLoss = this.calculateAvgLoss();
    const turnover = this.calculateTurnover();

    // Benchmark comparison if available
    const benchmarkComparison = this.generateBenchmarkComparison();

    const metrics: BacktestMetrics = {
      totalReturn,
      annualizedReturn,
      sharpeRatio,
      sortinoRatio,
      calmarRatio,
      maxDrawdown,
      volatility,
      winRate,
      profitFactor,
      avgTradeReturn: this.calculateAvgTradeReturn(),
      maxConsecutiveWins: this.calculateMaxConsecutiveWins(),
      maxConsecutiveLosses: this.calculateMaxConsecutiveLosses(),
      totalTrades: tradeRecords.length,
      winningTrades,
      losingTrades,
      avgWin,
      avgLoss,
      avgHoldTime: this.calculateAvgHoldTime(),
      turnover,
      benchmarkComparison,
    };

    const totalCommission = tradeRecords.reduce(
      (sum, t) => sum + t.commission,
      0,
    );
    const totalSlippage = tradeRecords.reduce(
      (sum, t) => sum + t.slippage * t.quantity,
      0,
    );

    return {
      backtestId: BacktestId.new(),
      config: this.config.backtestConfig,
      startTime: this.startTime,
      endTime: this.endTime,
      duration: this.endTime.getTime() - this.startTime.getTime(),
      totalReturn,
      annualizedReturn,
      volatility,
      sharpeRatio,
      sortinoRatio,
      calmarRatio,
      maxDrawdown,
      maxDrawdownDuration: 0,
      totalTrades: tradeRecords.length,
      winningTrades,
      losingTrades,
      winRate,
      avgWin,
      avgLoss,
      profitFactor,
      expectancy: this.calculateAvgTradeReturn(),
      totalCommission,
      totalSlippage,
      totalTurnover: turnover,
      equityCurve,
      drawdownCurve: this.drawdownCurve,
      monthlyReturns: {},
      yearlyReturns: {},
      rollingSharpe: this.rollingMetrics,
      rollingVolatility: [],
      rollingMetrics: this.rollingMetrics,
      benchmarkComparison,
      positionsHistory: this.portfolioSnapshots,
      tradeLog: tradeRecords,
      trades: tradeRecords,
      portfolioSnapshots: this.portfolioSnapshots,
      metrics,
    };
  }

  /** Calculate returns from equity curve */
  private calculateReturns(equityCurve: EquityPoint[]): number[] {
    const returns: number[] = [];
    for (let i = 1; i < equityCurve.length; i++) {
      const prev = equityCurve[i - 1]!.equity;
      const curr = equityCurve[i]!.equity;
      if (prev > 0) {
        returns.push((curr - prev) / prev);
      }
    }
    return returns;
  }

  /** Calculate Sharpe ratio */
  private calculateSharpe(returns: number[]): number {
    if (returns.length < 2) return 0;
    const mean = returns.reduce((a, b) => a + b, 0) / returns.length;
    const std = Math.sqrt(
      returns.reduce((a, b) => a + (b - mean) ** 2, 0) / (returns.length - 1),
    );
    return std > 0 ? (mean / std) * Math.sqrt(252) : 0;
  }

  /** Calculate Sortino ratio */
  private calculateSortino(returns: number[]): number {
    if (returns.length < 2) return 0;
    const mean = returns.reduce((a, b) => a + b, 0) / returns.length;
    const downsideReturns = returns.filter((r) => r < 0);
    if (downsideReturns.length === 0) return mean > 0 ? Infinity : 0;
    const downsideStd = Math.sqrt(
      downsideReturns.reduce((a, b) => a + b ** 2, 0) / downsideReturns.length,
    );
    return downsideStd > 0 ? (mean / downsideStd) * Math.sqrt(252) : 0;
  }

  /** Calculate volatility */
  private calculateVolatility(returns: number[]): number {
    if (returns.length < 2) return 0;
    const mean = returns.reduce((a, b) => a + b, 0) / returns.length;
    const variance =
      returns.reduce((a, b) => a + (b - mean) ** 2, 0) / (returns.length - 1);
    return Math.sqrt(variance) * Math.sqrt(252);
  }

  /** Calculate win rate */
  private calculateWinRate(): number {
    const trades = this.portfolioManager.getTradeRecords();
    if (trades.length === 0) return 0;
    const wins = trades.filter((t) => t.pnl > 0).length;
    return wins / trades.length;
  }

  /** Calculate profit factor */
  private calculateProfitFactor(): number {
    const trades = this.portfolioManager.getTradeRecords();
    const grossProfit = trades
      .filter((t) => t.pnl > 0)
      .reduce((a, b) => a + b.pnl, 0);
    const grossLoss = Math.abs(
      trades.filter((t) => t.pnl < 0).reduce((a, b) => a + b.pnl, 0),
    );
    return grossLoss > 0
      ? grossProfit / grossLoss
      : grossProfit > 0
        ? Infinity
        : 0;
  }

  /** Calculate average trade return */
  private calculateAvgTradeReturn(): number {
    const trades = this.portfolioManager.getTradeRecords();
    if (trades.length === 0) return 0;
    return trades.reduce((a, b) => a + b.pnl, 0) / trades.length;
  }

  /** Calculate max consecutive wins */
  private calculateMaxConsecutiveWins(): number {
    const trades = this.portfolioManager.getTradeRecords();
    let maxStreak = 0;
    let currentStreak = 0;
    for (const trade of trades) {
      if (trade.pnl > 0) {
        currentStreak++;
        maxStreak = Math.max(maxStreak, currentStreak);
      } else {
        currentStreak = 0;
      }
    }
    return maxStreak;
  }

  /** Calculate max consecutive losses */
  private calculateMaxConsecutiveLosses(): number {
    const trades = this.portfolioManager.getTradeRecords();
    let maxStreak = 0;
    let currentStreak = 0;
    for (const trade of trades) {
      if (trade.pnl < 0) {
        currentStreak++;
        maxStreak = Math.max(maxStreak, currentStreak);
      } else {
        currentStreak = 0;
      }
    }
    return maxStreak;
  }

  /** Calculate average win */
  private calculateAvgWin(): number {
    const trades = this.portfolioManager
      .getTradeRecords()
      .filter((t) => t.pnl > 0);
    if (trades.length === 0) return 0;
    return trades.reduce((a, b) => a + b.pnl, 0) / trades.length;
  }

  /** Calculate average loss */
  private calculateAvgLoss(): number {
    const trades = this.portfolioManager
      .getTradeRecords()
      .filter((t) => t.pnl < 0);
    if (trades.length === 0) return 0;
    return trades.reduce((a, b) => a + b.pnl, 0) / trades.length;
  }

  /** Calculate average hold time */
  private calculateAvgHoldTime(): number {
    // Would need entry/exit timestamps per trade
    return 0;
  }

  /** Calculate turnover */
  private calculateTurnover(): number {
    const trades = this.portfolioManager.getTradeRecords();
    const totalVolume = trades.reduce(
      (a, b) => a + b.entryPrice * b.quantity,
      0,
    );
    const avgEquity =
      this.equityCurve.reduce((a, b) => a + b.equity, 0) /
      Math.max(1, this.equityCurve.length);
    return avgEquity > 0 ? totalVolume / avgEquity : 0;
  }

  /** Annualize return */
  private annualizeReturn(totalReturn: number, start: Date, end: Date): number {
    const years =
      (end.getTime() - start.getTime()) / (365.25 * 24 * 60 * 60 * 1000);
    return years > 0 ? Math.pow(1 + totalReturn, 1 / years) - 1 : totalReturn;
  }

  /** Generate benchmark comparison */
  private generateBenchmarkComparison(): BenchmarkComparison | undefined {
    // Would compare against benchmark if provided
    return undefined;
  }
}

/**
 * Backtest Engine Builder for fluent configuration
 */
export class BacktestEngineBuilder {
  private config: Partial<BacktestEngineConfig> = {};

  withBacktestConfig(config: BacktestConfig): this {
    this.config.backtestConfig = config;
    return this;
  }

  withMarketSimulator(config: Partial<MarketSimulatorConfig>): this {
    this.config.marketSimulator = config;
    return this;
  }

  withFillModel(config: Partial<FillModelConfig>): this {
    this.config.fillModel = config;
    return this;
  }

  withTransactionCostModel(model: CompositeTransactionCostModel): this {
    this.config.transactionCostModel = model;
    return this;
  }

  withVerbose(enabled: boolean = true): this {
    this.config.verbose = enabled;
    return this;
  }

  withProgressCallback(
    callback: (progress: number, message: string) => void,
  ): this {
    this.config.onProgress = callback;
    return this;
  }

  withEventCallback(callback: (event: MarketEvent) => void): this {
    this.config.onEvent = callback;
    return this;
  }

  withMarketData(events: MarketEvent[]): this {
    this.config.marketData = events;
    return this;
  }

  withSectorMap(sectorMap: Record<string, string>): this {
    this.config.sectorMap = sectorMap;
    return this;
  }

  build(): BacktestEngine {
    if (!this.config.backtestConfig) {
      throw new Error("BacktestConfig is required");
    }
    return new BacktestEngine(this.config as BacktestEngineConfig);
  }
}

/**
 * Run a simple backtest with a strategy function
 */
export async function runBacktest(
  strategy: Strategy,
  config: BacktestConfig,
  options: {
    marketSimulator?: Partial<MarketSimulatorConfig>;
    fillModel?: Partial<FillModelConfig>;
    transactionCostModel?: CompositeTransactionCostModel;
    marketData?: MarketEvent[];
    sectorMap?: Record<string, string>;
    verbose?: boolean;
    onProgress?: (progress: number, message: string) => void;
  } = {},
): Promise<BacktestResult> {
  const builder = new BacktestEngineBuilder()
    .withBacktestConfig(config)
    .withMarketSimulator(options.marketSimulator ?? {})
    .withFillModel(options.fillModel ?? {})
    .withTransactionCostModel(
      options.transactionCostModel ??
        TransactionCostModelFactory.createDefault(),
    )
    .withVerbose(options.verbose ?? false);

  if (options.marketData) {
    builder.withMarketData(options.marketData);
  }
  if (options.sectorMap) {
    builder.withSectorMap(options.sectorMap);
  }

  if (options.onProgress) {
    builder.withProgressCallback(options.onProgress);
  }

  const engine = builder.build();

  engine.setStrategy(strategy);
  return engine.run();
}
