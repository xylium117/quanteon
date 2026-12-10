/**
 * @quanteon/backtest - Market Simulator
 *
 * Event-driven market simulation with realistic market dynamics.
 */

import {
  Side,
  Order,
  Fill,
  OrderType,
  OrderStatus,
  TimeInForce,
  MarketSnapshot,
  MarketEvent,
  BacktestConfig,
  TransactionCostModel,
  PortfolioState,
  Position,
} from "./types";
import { OrderBook, OrderBookManager, OrderBookSnapshot } from "./orderBook";
import {
  FillModel,
  FillModelConfig,
  FillResult,
  QueuePosition,
} from "./fillModel";

/** Market simulator configuration */
export interface MarketSimulatorConfig {
  /** Fill model configuration */
  fillModel: FillModelConfig;
  /** Enable order book simulation */
  useOrderBook: boolean;
  /** Enable slippage model */
  enableSlippage: boolean;
  /** Base slippage in basis points */
  baseSlippageBps: number;
  /** Slippage volatility */
  slippageVolatility: number;
  /** Enable partial fills */
  enablePartialFills: boolean;
  /** Market hours (exchange timezone) */
  marketHours: { open: string; close: string; timezone: string };
  /** Enable pre/post market */
  extendedHours: boolean;
  /** Random seed for reproducibility */
  seed?: number;
}

/** Default market simulator config */
export const DEFAULT_MARKET_SIMULATOR_CONFIG: MarketSimulatorConfig = {
  fillModel: {
    baseLatencyMs: 1.0,
    latencyJitterMs: 0.5,
    partialFillProbability: 0.1,
    minPartialFillRatio: 0.1,
    queueModel: "price-time",
    adverseSelection: true,
    adverseSelectionAlpha: 0.05,
    trackQueuePosition: true,
  },
  useOrderBook: true,
  enableSlippage: true,
  baseSlippageBps: 1.0,
  slippageVolatility: 0.5,
  enablePartialFills: true,
  marketHours: { open: "09:30", close: "16:00", timezone: "America/New_York" },
  extendedHours: false,
};

/** Order submission result */
export interface OrderSubmissionResult {
  orderId: string;
  accepted: boolean;
  reason?: string;
  estimatedFillTime?: Date;
  queuePosition?: QueuePosition;
}

/** Market state */
export interface MarketState {
  timestamp: Date;
  snapshots: Map<string, MarketSnapshot>;
  orderBooks: Map<string, OrderBook>;
  eventQueue: MarketEvent[];
  isMarketOpen: boolean;
}

/** Execution report with fill details */
export interface ExecutionReport {
  orderId: string;
  symbol: string;
  side: Side;
  orderType: OrderType;
  quantity: number;
  filledQuantity: number;
  remainingQuantity: number;
  avgFillPrice: number;
  status: OrderStatus;
  fills: Fill[];
  commission: number;
  slippage: number;
  timestamp: Date;
  latencyMs: number;
}

/**
 * Market Simulator - Event-driven market simulation
 */
export class MarketSimulator {
  private config: MarketSimulatorConfig;
  private orderBooks: OrderBookManager;
  private fillModel: FillModel;
  private marketState: MarketState;
  private orderHistory: Map<string, Order> = new Map();
  private fillHistory: Fill[] = [];
  private executionReports: ExecutionReport[] = [];
  private eventHandlers: Map<string, (event: MarketEvent) => void> = new Map();
  private rng: () => number;

  constructor(config: Partial<MarketSimulatorConfig> = {}) {
    this.config = { ...DEFAULT_MARKET_SIMULATOR_CONFIG, ...config };
    this.orderBooks = new OrderBookManager();
    this.fillModel = new FillModel(this.config.fillModel);
    this.rng = this.config.seed
      ? this.createSeededRNG(this.config.seed)
      : Math.random;

    this.marketState = {
      timestamp: new Date(),
      snapshots: new Map(),
      orderBooks: new Map(),
      eventQueue: [],
      isMarketOpen: false,
    };

    // Link fill model to order books
    this.fillModel.setOrderBook(new OrderBook("default"));
  }

  /** Create seeded RNG for reproducibility */
  private createSeededRNG(seed: number): () => number {
    let state = seed;
    return () => {
      state = (state * 1664525 + 1013904223) % 4294967296;
      return state / 4294967296;
    };
  }

  /** Initialize simulator with market data */
  initialize(
    symbols: string[],
    initialPrices: Map<string, number>,
    timestamp: Date,
  ): void {
    this.marketState.timestamp = timestamp;
    this.marketState.isMarketOpen = this.isMarketOpen(timestamp);

    for (const symbol of symbols) {
      const price = initialPrices.get(symbol) ?? 100;
      const book = this.orderBooks.getBook(symbol);
      this.marketState.orderBooks.set(symbol, book);

      // Create initial snapshot
      const snapshot: MarketSnapshot = {
        timestamp,
        symbol,
        bid: price - 0.01,
        ask: price + 0.01,
        last: price,
        bidSize: 10000,
        askSize: 10000,
        volume: 0,
        vwap: price,
      };
      this.marketState.snapshots.set(symbol, snapshot);
    }
  }

  /** Submit order to market */
  submitOrder(order: Order): OrderSubmissionResult {
    // Validate order
    const validation = this.validateOrder(order);
    if (!validation.valid) {
      return {
        orderId: order.id,
        accepted: false,
        reason: validation.reason,
      };
    }

    // Store order
    this.orderHistory.set(order.id, order);

    // Check market hours
    if (!this.marketState.isMarketOpen && !this.config.extendedHours) {
      return {
        orderId: order.id,
        accepted: false,
        reason: "Market is closed",
      };
    }

    // Add to order book if limit order
    if (this.config.useOrderBook && this.isLimitOrder(order)) {
      const book = this.orderBooks.getBook(order.symbol);
      book.addOrder(order);
      this.marketState.orderBooks.set(order.symbol, book);

      const queuePos = this.fillModel.getQueuePosition(order.id);
      return {
        orderId: order.id,
        accepted: true,
        estimatedFillTime: queuePos?.estimatedFillTime,
        queuePosition: queuePos,
      };
    }

    // Market order - immediate execution attempt
    const snapshot = this.marketState.snapshots.get(order.symbol);
    if (snapshot) {
      this.executeOrder(order, snapshot);
    }
    return {
      orderId: order.id,
      accepted: true,
    };
  }

  /** Cancel order */
  cancelOrder(orderId: string): boolean {
    const order = this.orderHistory.get(orderId);
    if (!order) {
      return false;
    }

    if (
      order.status === OrderStatus.Filled ||
      order.status === OrderStatus.Cancelled
    ) {
      return false;
    }

    // Remove from order book
    const book = this.orderBooks.getBookIfExists(order.symbol);
    if (book) {
      book.removeOrder(orderId);
    }

    // Update order status
    order.status = OrderStatus.Cancelled;
    order.updatedAt = new Date();

    return true;
  }

  /** Process market event (price update, trade, etc.) */
  processEvent(event: MarketEvent): void {
    this.marketState.timestamp = event.timestamp;
    this.marketState.isMarketOpen = this.isMarketOpen(event.timestamp);

    // Update snapshot
    const snapshot = this.marketState.snapshots.get(event.symbol);
    if (snapshot) {
      this.updateSnapshot(snapshot, event);
      this.marketState.snapshots.set(event.symbol, snapshot);
    }

    // Process pending orders
    this.processPendingOrders(event.symbol);

    // Emit event to handlers
    for (const handler of this.eventHandlers.values()) {
      handler(event);
    }
  }

  /** Process all pending orders for a symbol */
  private processPendingOrders(symbol: string): void {
    const book = this.orderBooks.getBookIfExists(symbol);
    const snapshot = this.marketState.snapshots.get(symbol);
    if (!book || !snapshot) return;

    // Get all active orders
    const orders = book
      .getOrders()
      .filter(
        (o) =>
          o.status === OrderStatus.New ||
          o.status === OrderStatus.PartiallyFilled,
      );

    for (const order of orders) {
      if (this.isOrderMarketable(order, snapshot)) {
        this.executeOrder(order, snapshot);
      }
    }
  }

  /** Execute order against market */
  private executeOrder(
    order: Order,
    snapshot: MarketSnapshot,
  ): ExecutionReport | null {
    const book = this.orderBooks.getBookIfExists(order.symbol);
    if (!book) return null;

    let fills: Fill[] = [];
    let totalCommission = 0;
    let totalSlippage = 0;

    let usedBookMatch = false;
    if (this.config.useOrderBook) {
      // Use order book matching
      const bookFills = book.matchOrder(order);
      if (bookFills.length > 0) {
        usedBookMatch = true;
        fills = bookFills.map((f) => ({
          ...f,
          timestamp: new Date(
            snapshot.timestamp.getTime() + this.fillModel.getConfig().baseLatencyMs,
          ),
        }));
      }
    }

    if (fills.length === 0) {
      // Fall back to snapshot-based fill model when book has no resting liquidity
      const result = this.fillModel.simulateFill(order, snapshot);
      fills = result.fills.map((f) => ({
        ...f,
        timestamp: new Date(
          snapshot.timestamp.getTime() + result.latencyMs,
        ),
      }));
    }

    if (fills.length === 0) return null;

    // Calculate commission and slippage
    for (const fill of fills) {
      const commission = this.calculateCommission(fill, order);
      const slippage = this.calculateSlippage(fill, snapshot, order);
      totalCommission += commission;
      totalSlippage += slippage;
      fill.commission = commission;
    }

    // Update order
    const totalFilled = fills.reduce((sum, f) => sum + f.quantity, 0);
    const avgFillPrice =
      fills.reduce((sum, f) => sum + f.price * f.quantity, 0) / totalFilled;

    if (!usedBookMatch) {
      order.filledQuantity += totalFilled;
    }
    order.avgFillPrice = avgFillPrice;
    order.updatedAt = snapshot.timestamp;

    if (order.filledQuantity >= order.quantity) {
      order.status = OrderStatus.Filled;
    } else {
      order.status = OrderStatus.PartiallyFilled;
    }

    // Check TIF
    if (
      order.timeInForce.type === "IOC" &&
      order.status !== OrderStatus.Filled
    ) {
      order.status = OrderStatus.Cancelled;
    } else if (
      order.timeInForce.type === "FOK" &&
      order.status !== OrderStatus.Filled
    ) {
      // FOK - cancel if not fully filled
      order.status = OrderStatus.Cancelled;
      order.filledQuantity = 0;
      fills = [];
    }

    // Create execution report
    const report: ExecutionReport = {
      orderId: order.id,
      symbol: order.symbol,
      side: order.side,
      orderType: order.orderType,
      quantity: order.quantity,
      filledQuantity: order.filledQuantity,
      remainingQuantity: order.quantity - order.filledQuantity,
      avgFillPrice: order.avgFillPrice,
      status: order.status,
      fills,
      commission: totalCommission,
      slippage: totalSlippage,
      timestamp: this.marketState.timestamp,
      latencyMs: fills[0]
        ? fills[0].timestamp.getTime() - this.marketState.timestamp.getTime()
        : 0,
    };

    this.executionReports.push(report);
    this.fillHistory.push(...fills);

    return report;
  }

  /** Calculate commission for fill */
  private calculateCommission(fill: Fill, order: Order): number {
    // Simple per-share commission
    const perShare = 0.005; // $0.005 per share
    return fill.quantity * perShare;
  }

  /** Calculate slippage for fill */
  private calculateSlippage(
    fill: Fill,
    snapshot: MarketSnapshot,
    order: Order,
  ): number {
    if (!this.config.enableSlippage) return 0;

    const midPrice = snapshot.vwap ?? snapshot.last ?? fill.price;
    const expectedPrice =
      order.side === Side.Buy
        ? (snapshot.ask ?? midPrice)
        : (snapshot.bid ?? midPrice);
    const slippage =
      order.side === Side.Buy
        ? (fill.price - expectedPrice) / expectedPrice
        : (expectedPrice - fill.price) / expectedPrice;

    return Math.abs(slippage) * 10000; // Return in basis points
  }

  /** Validate order */
  private validateOrder(order: Order): { valid: boolean; reason?: string } {
    if (order.quantity <= 0) {
      return { valid: false, reason: "Invalid quantity" };
    }
    if (order.symbol.length === 0) {
      return { valid: false, reason: "Missing symbol" };
    }
    if (this.isLimitOrder(order)) {
      const price = this.getOrderPrice(order);
      if (price === undefined || price <= 0) {
        return { valid: false, reason: "Invalid limit price" };
      }
    }
    return { valid: true };
  }

  /** Check if order is limit order */
  private isLimitOrder(order: Order): boolean {
    return (
      order.orderType.type === "Limit" || order.orderType.type === "StopLimit"
    );
  }

  /** Get order price */
  private getOrderPrice(order: Order): number | undefined {
    switch (order.orderType.type) {
      case "Limit":
        return order.orderType.price;
      case "StopLimit":
        return order.orderType.limitPrice;
      default:
        return undefined;
    }
  }

  /** Check if order is marketable */
  private isOrderMarketable(order: Order, snapshot: MarketSnapshot): boolean {
    const price = this.getOrderPrice(order);
    if (price === undefined) return true; // Market orders

    if (order.side === Side.Buy) {
      return snapshot.ask !== undefined && price >= snapshot.ask;
    } else {
      return snapshot.bid !== undefined && price <= snapshot.bid;
    }
  }

  /** Update snapshot from market event */
  private updateSnapshot(snapshot: MarketSnapshot, event: MarketEvent): void {
    snapshot.timestamp = event.timestamp;
    switch (event.type) {
      case "Bar":
        snapshot.last = event.close;
        snapshot.volume = (snapshot.volume ?? 0) + event.volume;
        // Update VWAP
        const typicalPrice =
          (event.open + event.high + event.low + event.close) / 4;
        if (snapshot.volume > 0) {
          const prevVolume = snapshot.volume - event.volume;
          const prevVwap = snapshot.vwap ?? snapshot.last;
          snapshot.vwap =
            (prevVwap * prevVolume + typicalPrice * event.volume) /
            snapshot.volume;
        }
        break;
      case "Tick":
        snapshot.last = event.price ?? snapshot.last;
        snapshot.volume = (snapshot.volume ?? 0) + (event.volume ?? 0);
        if (event.price && event.volume) {
          const prevVolume = snapshot.volume - event.volume;
          const prevVwap = snapshot.vwap ?? snapshot.last;
          snapshot.vwap =
            (prevVwap * prevVolume + event.price * event.volume) /
            snapshot.volume;
        }
        break;
      case "Quote":
        if (event.bid !== undefined) snapshot.bid = event.bid;
        if (event.ask !== undefined) snapshot.ask = event.ask;
        if (event.bidSize !== undefined) snapshot.bidSize = event.bidSize;
        if (event.askSize !== undefined) snapshot.askSize = event.askSize;
        break;
      case "CorporateAction":
        // Handle corporate actions if needed
        break;
    }
  }

  /** Check if market is open */
  private isMarketOpen(timestamp: Date): boolean {
    const hours = timestamp.getUTCHours();
    const minutes = timestamp.getUTCMinutes();
    const timeInMinutes = hours * 60 + minutes;
    const openTime = this.parseTime(this.config.marketHours.open);
    const closeTime = this.parseTime(this.config.marketHours.close);
    return timeInMinutes >= openTime && timeInMinutes <= closeTime;
  }

  /** Parse HH:MM to minutes */
  private parseTime(time: string): number {
    const parts = time.split(":").map(Number);
    const hours = parts[0] ?? 0;
    const minutes = parts[1] ?? 0;
    return hours * 60 + minutes;
  }

  /** Register event handler */
  onEvent(eventType: string, handler: (event: MarketEvent) => void): void {
    this.eventHandlers.set(eventType, handler);
  }

  /** Get current market snapshot */
  getSnapshot(symbol: string): MarketSnapshot | undefined {
    return this.marketState.snapshots.get(symbol);
  }

  /** Get all snapshots */
  getAllSnapshots(): Map<string, MarketSnapshot> {
    return new Map(this.marketState.snapshots);
  }

  /** Get order book */
  getOrderBook(symbol: string): OrderBook | undefined {
    return this.orderBooks.getBookIfExists(symbol);
  }

  /** Get order by ID */
  getOrder(orderId: string): Order | undefined {
    return this.orderHistory.get(orderId);
  }

  /** Get execution reports */
  getExecutionReports(): ExecutionReport[] {
    return [...this.executionReports];
  }

  /** Get fill history */
  getFillHistory(): Fill[] {
    return [...this.fillHistory];
  }

  /** Get current timestamp */
  getTimestamp(): Date {
    return this.marketState.timestamp;
  }

  /** Set timestamp (for time travel) */
  setTimestamp(timestamp: Date): void {
    this.marketState.timestamp = timestamp;
    this.marketState.isMarketOpen = this.isMarketOpen(timestamp);
  }

  /** Reset simulator */
  reset(): void {
    this.orderBooks.clear();
    this.orderHistory.clear();
    this.fillHistory = [];
    this.executionReports = [];
    this.marketState = {
      timestamp: new Date(),
      snapshots: new Map(),
      orderBooks: new Map(),
      eventQueue: [],
      isMarketOpen: false,
    };
  }

  /** Get fill model */
  getFillModel(): FillModel {
    return this.fillModel;
  }

  /** Get order book manager */
  getOrderBookManager(): OrderBookManager {
    return this.orderBooks;
  }
}

/**
 * Market Simulator Builder for fluent configuration
 */
export class MarketSimulatorBuilder {
  private config: Partial<MarketSimulatorConfig> = {};

  withFillModel(config: Partial<FillModelConfig>): this {
    this.config.fillModel = {
      ...DEFAULT_MARKET_SIMULATOR_CONFIG.fillModel,
      ...config,
    };
    return this;
  }

  withOrderBook(enabled: boolean = true): this {
    this.config.useOrderBook = enabled;
    return this;
  }

  withSlippage(
    enabled: boolean,
    baseBps: number = 1.0,
    volatility: number = 0.5,
  ): this {
    this.config.enableSlippage = enabled;
    this.config.baseSlippageBps = baseBps;
    this.config.slippageVolatility = volatility;
    return this;
  }

  withMarketHours(
    open: string,
    close: string,
    timezone: string = "America/New_York",
  ): this {
    this.config.marketHours = { open, close, timezone };
    return this;
  }

  withExtendedHours(enabled: boolean = true): this {
    this.config.extendedHours = enabled;
    return this;
  }

  withSeed(seed: number): this {
    this.config.seed = seed;
    return this;
  }

  build(): MarketSimulator {
    return new MarketSimulator(this.config);
  }
}
