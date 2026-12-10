/**
 * @quanteon/backtest - Fill Model
 *
 * Realistic fill simulation with queue position, latency, and partial fills.
 */

import {
  Side,
  Order,
  Fill,
  OrderType,
  OrderStatus,
  TimeInForce,
  LiquidityFlag,
  MarketSnapshot,
} from "./types";
import { OrderBook, PriceLevel } from "./orderBook";

/** Fill model configuration */
export interface FillModelConfig {
  /** Base latency in milliseconds */
  baseLatencyMs: number;
  /** Latency jitter (std dev) in milliseconds */
  latencyJitterMs: number;
  /** Probability of partial fill (0-1) */
  partialFillProbability: number;
  /** Minimum fill ratio for partial fills */
  minPartialFillRatio: number;
  /** Queue position model */
  queueModel: QueueModel;
  /** Whether to simulate adverse selection */
  adverseSelection: boolean;
  /** Adverse selection alpha (probability of queue jumping) */
  adverseSelectionAlpha: number;
  /** Whether to use realistic queue position tracking */
  trackQueuePosition: boolean;
}

/** Queue position models */
export type QueueModel = "fifo" | "pro-rata" | "price-time" | "configurable";

/** Order queue position */
export interface QueuePosition {
  orderId: string;
  position: number;
  quantityAhead: number;
  estimatedFillTime: Date | undefined;
}

/** Fill simulation result */
export interface FillResult {
  fills: Fill[];
  remainingQuantity: number;
  queuePosition: QueuePosition | undefined;
  latencyMs: number;
  adverseSelectionApplied: boolean;
}

/** Default fill model configuration */
export const DEFAULT_FILL_MODEL_CONFIG: FillModelConfig = {
  baseLatencyMs: 1.0,
  latencyJitterMs: 0.5,
  partialFillProbability: 0.1,
  minPartialFillRatio: 0.1,
  queueModel: "price-time",
  adverseSelection: true,
  adverseSelectionAlpha: 0.05,
  trackQueuePosition: true,
};

/**
 * Fill Model - Simulates realistic order execution
 */
export class FillModel {
  private config: FillModelConfig;
  private queuePositions: Map<string, QueuePosition> = new Map();
  private orderBook: OrderBook | undefined;

  constructor(config: Partial<FillModelConfig> = {}) {
    this.config = { ...DEFAULT_FILL_MODEL_CONFIG, ...config };
  }

  /** Set order book for queue position tracking */
  setOrderBook(book: OrderBook): void {
    this.orderBook = book;
  }

  /** Simulate fill for an order against market snapshot */
  simulateFill(
    order: Order,
    snapshot: MarketSnapshot,
    availableLiquidity: number = Infinity,
  ): FillResult {
    // Calculate latency
    const latencyMs = this.simulateLatency();

    // Check if order is marketable
    if (!this.isMarketable(order, snapshot)) {
      return {
        fills: [],
        remainingQuantity: order.quantity - order.filledQuantity,
        queuePosition: this.config.trackQueuePosition
          ? this.getQueuePosition(order.id)
          : undefined,
        latencyMs,
        adverseSelectionApplied: false,
      };
    }

    // Determine fill price
    const fillPrice = this.getFillPrice(order, snapshot);

    // Calculate available quantity
    const remainingQty = order.quantity - order.filledQuantity;
    const maxFillQty = Math.min(remainingQty, availableLiquidity);

    // Apply partial fill logic
    let fillQuantity = maxFillQty;
    let adverseSelectionApplied = false;

    if (this.shouldPartialFill(maxFillQty)) {
      const ratio = this.getPartialFillRatio();
      fillQuantity = Math.max(1, Math.floor(maxFillQty * ratio));
      fillQuantity = Math.min(fillQuantity, maxFillQty);
    }

    // Apply adverse selection (queue jumping)
    if (
      this.config.adverseSelection &&
      Math.random() < this.config.adverseSelectionAlpha
    ) {
      adverseSelectionApplied = true;
      // Reduce fill quantity due to adverse selection
      fillQuantity = Math.max(1, Math.floor(fillQuantity * 0.5));
    }

    // Create fill
    const fill: Fill = {
      id: this.generateFillId(order.symbol),
      orderId: order.id,
      symbol: order.symbol,
      side: order.side,
      quantity: fillQuantity,
      price: fillPrice,
      commission: 0, // Calculated by transaction cost model
      timestamp: new Date(Date.now() + latencyMs),
      liquidity: this.getLiquidityFlag(order),
    };

    // Update queue position
    let queuePosition: QueuePosition | undefined;
    if (this.config.trackQueuePosition && this.orderBook) {
      queuePosition = this.updateQueuePosition(order, fillQuantity);
    }

    return {
      fills: [fill],
      remainingQuantity: remainingQty - fillQuantity,
      queuePosition,
      latencyMs,
      adverseSelectionApplied,
    };
  }

  /** Simulate fill using order book (more realistic) */
  simulateFillWithBook(order: Order, book: OrderBook): FillResult {
    const fills: Fill[] = [];
    const remainingQty = order.quantity - order.filledQuantity;

    // Match against order book
    const bookFills = book.matchOrder(order);

    for (const fill of bookFills) {
      fills.push({
        ...fill,
        commission: 0,
        timestamp: new Date(Date.now() + this.simulateLatency()),
      });
    }

    const totalFilled = fills.reduce((sum, f) => sum + f.quantity, 0);

    return {
      fills,
      remainingQuantity: remainingQty - totalFilled,
      queuePosition: this.config.trackQueuePosition
        ? this.getQueuePosition(order.id)
        : undefined,
      latencyMs: this.simulateLatency(),
      adverseSelectionApplied: false,
    };
  }

  /** Check if order is marketable against snapshot */
  private isMarketable(order: Order, snapshot: MarketSnapshot): boolean {
    const orderPrice = this.getOrderLimitPrice(order);
    if (orderPrice === undefined) {
      return true; // Market orders always marketable
    }

    if (order.side === Side.Buy) {
      return snapshot.ask !== undefined && orderPrice >= snapshot.ask;
    } else {
      return snapshot.bid !== undefined && orderPrice <= snapshot.bid;
    }
  }

  /** Get fill price based on order type and market */
  private getFillPrice(order: Order, snapshot: MarketSnapshot): number {
    const orderPrice = this.getOrderLimitPrice(order);

    if (orderPrice === undefined) {
      // Market order - fill at best available
      return order.side === Side.Buy
        ? (snapshot.ask ?? snapshot.last ?? 0)
        : (snapshot.bid ?? snapshot.last ?? 0);
    }

    // Limit order - fill at limit price or better
    if (order.side === Side.Buy) {
      const ask = snapshot.ask ?? snapshot.last ?? orderPrice;
      return Math.min(orderPrice, ask);
    } else {
      const bid = snapshot.bid ?? snapshot.last ?? orderPrice;
      return Math.max(orderPrice, bid);
    }
  }

  /** Get order limit price */
  private getOrderLimitPrice(order: Order): number | undefined {
    switch (order.orderType.type) {
      case "Limit":
        return order.orderType.price;
      case "StopLimit":
        return order.orderType.limitPrice;
      default:
        return undefined;
    }
  }

  /** Simulate network/exchange latency */
  private simulateLatency(): number {
    const base = this.config.baseLatencyMs;
    const jitter = this.config.latencyJitterMs * (Math.random() - 0.5) * 2;
    return Math.max(0, base + jitter);
  }

  /** Determine if partial fill should occur */
  private shouldPartialFill(availableQty: number): boolean {
    if (availableQty <= 1) return false;
    return Math.random() < this.config.partialFillProbability;
  }

  /** Get partial fill ratio */
  private getPartialFillRatio(): number {
    return (
      this.config.minPartialFillRatio +
      Math.random() * (1 - this.config.minPartialFillRatio)
    );
  }

  /** Get liquidity flag for order */
  private getLiquidityFlag(order: Order): LiquidityFlag {
    // Market orders are takers, limit orders are makers
    // In reality, this depends on whether order crosses spread
    switch (order.orderType.type) {
      case "Market":
      case "Stop":
        return LiquidityFlag.Taker;
      case "Limit":
      case "StopLimit":
        return LiquidityFlag.Maker;
      default:
        return LiquidityFlag.Taker;
    }
  }

  /** Update queue position after fill */
  private updateQueuePosition(order: Order, filledQty: number): QueuePosition {
    if (!this.orderBook) {
      return (
        this.getQueuePosition(order.id) ?? {
          orderId: order.id,
          position: 0,
          quantityAhead: 0,
          estimatedFillTime: undefined,
        }
      );
    }

    const price = this.getOrderLimitPrice(order);
    if (price === undefined) {
      return {
        orderId: order.id,
        position: 0,
        quantityAhead: 0,
        estimatedFillTime: undefined,
      };
    }

    const book = order.side === Side.Buy ? "bids" : "asks";
    // @ts-ignore - accessing private for queue calculation
    const bookMap = this.orderBook[book];
    const level = bookMap.get(price);

    if (!level) {
      return {
        orderId: order.id,
        position: 0,
        quantityAhead: 0,
        estimatedFillTime: undefined,
      };
    }

    // Find our position in queue
    let position = 0;
    let qtyAhead = 0;
    for (const o of level.orders) {
      if (o.id === order.id) break;
      position++;
      qtyAhead += o.quantity - o.filledQuantity;
    }

    const queuePos: QueuePosition = {
      orderId: order.id,
      position,
      quantityAhead: qtyAhead,
      estimatedFillTime:
        qtyAhead > 0 ? new Date(Date.now() + qtyAhead * 10) : undefined, // Rough estimate
    };

    this.queuePositions.set(order.id, queuePos);
    return queuePos;
  }

  /** Get current queue position */
  getQueuePosition(orderId: string): QueuePosition | undefined {
    return this.queuePositions.get(orderId);
  }

  /** Generate fill ID */
  private generateFillId(symbol: string): string {
    return `${symbol}-FILL-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
  }

  /** Clear queue positions */
  clearQueuePositions(): void {
    this.queuePositions.clear();
  }

  /** Get config */
  getConfig(): FillModelConfig {
    return { ...this.config };
  }

  /** Update config */
  updateConfig(config: Partial<FillModelConfig>): void {
    this.config = { ...this.config, ...config };
  }
}

/**
 * Advanced Fill Model with more sophisticated queue dynamics
 */
export class AdvancedFillModel extends FillModel {
  private fillHistory: Fill[] = [];
  private venueLatencyProfile: Map<string, { mean: number; std: number }> =
    new Map();

  constructor(config: Partial<FillModelConfig> = {}) {
    super(config);
    // Default venue latency profiles (in ms)
    this.venueLatencyProfile.set("NYSE", { mean: 0.5, std: 0.2 });
    this.venueLatencyProfile.set("NASDAQ", { mean: 0.3, std: 0.1 });
    this.venueLatencyProfile.set("ARCA", { mean: 0.8, std: 0.3 });
    this.venueLatencyProfile.set("BATS", { mean: 0.4, std: 0.15 });
  }

  /** Set venue latency profile */
  setVenueLatency(venue: string, meanMs: number, stdMs: number): void {
    this.venueLatencyProfile.set(venue, { mean: meanMs, std: stdMs });
  }

  /** Simulate fill with venue-specific latency */
  simulateFillVenue(
    order: Order,
    snapshot: MarketSnapshot,
    venue: string,
    availableLiquidity: number = Infinity,
  ): FillResult {
    const profile = this.venueLatencyProfile.get(venue) ?? {
      mean: 1.0,
      std: 0.5,
    };
    const latencyMs = Math.max(
      0,
      profile.mean + profile.std * (Math.random() - 0.5) * 2,
    );

    const result = this.simulateFill(order, snapshot, availableLiquidity);
    result.latencyMs = latencyMs;

    // Adjust timestamp for venue latency
    for (const fill of result.fills) {
      fill.timestamp = new Date(Date.now() + latencyMs);
    }

    return result;
  }

  /** Add fill to history */
  recordFill(fill: Fill): void {
    this.fillHistory.push(fill);
    if (this.fillHistory.length > 10000) {
      this.fillHistory.shift();
    }
  }

  /** Get fill history */
  getFillHistory(): Fill[] {
    return [...this.fillHistory];
  }

  /** Get fill statistics */
  getFillStats(): {
    totalFills: number;
    totalVolume: number;
    avgFillSize: number;
    avgLatencyMs: number;
    fillRate: number;
  } {
    if (this.fillHistory.length === 0) {
      return {
        totalFills: 0,
        totalVolume: 0,
        avgFillSize: 0,
        avgLatencyMs: 0,
        fillRate: 0,
      };
    }

    const totalVolume = this.fillHistory.reduce(
      (sum, f) => sum + f.quantity,
      0,
    );
    const avgFillSize = totalVolume / this.fillHistory.length;
    const avgLatencyMs =
      this.fillHistory.reduce((sum, f) => sum + f.timestamp.getTime(), 0) /
      this.fillHistory.length;

    return {
      totalFills: this.fillHistory.length,
      totalVolume,
      avgFillSize,
      avgLatencyMs,
      fillRate:
        this.fillHistory.length /
        Math.max(
          1,
          (Date.now() - (this.fillHistory[0]?.timestamp.getTime() ?? Date.now())) / 1000,
        ),
    };
  }
}

/**
 * Queue Position Calculator for order book
 */
export class QueuePositionCalculator {
  private book: OrderBook;

  constructor(book: OrderBook) {
    this.book = book;
  }

  /** Calculate queue position for order */
  calculate(order: Order): QueuePosition {
    const price = this.getOrderPrice(order);
    if (price === undefined) {
      return {
        orderId: order.id,
        position: 0,
        quantityAhead: 0,
        estimatedFillTime: undefined,
      };
    }

    const side = order.side;
    const book = side === Side.Buy ? this.book["bids"] : this.book["asks"];
    // @ts-ignore - accessing private for queue calculation
    const level = book.get(price);

    if (!level) {
      return {
        orderId: order.id,
        position: 0,
        quantityAhead: 0,
        estimatedFillTime: undefined,
      };
    }

    let position = 0;
    let qtyAhead = 0;
    for (const o of level.orders) {
      if (o.id === order.id) break;
      position++;
      qtyAhead += o.quantity - o.filledQuantity;
    }

    return {
      orderId: order.id,
      position,
      quantityAhead: qtyAhead,
      estimatedFillTime:
        qtyAhead > 0 ? new Date(Date.now() + qtyAhead * 10) : undefined,
    };
  }

  /** Get all queue positions at price level */
  getAllQueuePositions(price: number, side: Side): QueuePosition[] {
    const book = side === Side.Buy ? this.book["bids"] : this.book["asks"];
    // @ts-ignore
    const level = book.get(price);

    if (!level) return [];

    return level.orders.map((order, index) => {
      const qtyAhead = level.orders
        .slice(0, index)
        .reduce((sum, o) => sum + o.quantity - o.filledQuantity, 0);
      return {
        orderId: order.id,
        position: index,
        quantityAhead: qtyAhead,
        estimatedFillTime:
          qtyAhead > 0 ? new Date(Date.now() + qtyAhead * 10) : undefined,
      };
    });
  }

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
}
