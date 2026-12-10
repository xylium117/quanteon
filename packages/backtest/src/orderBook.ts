/**
 * @quanteon/backtest - Order Book
 *
 * L2 order book reconstruction for realistic fill simulation.
 * Supports price-time priority matching.
 */

import {
  Side,
  LiquidityFlag,
  Order,
  Fill,
  OrderType,
  OrderStatus,
  MarketSnapshot,
} from "./types";

/** Price level in order book */
export interface PriceLevel {
  price: number;
  totalQuantity: number;
  orders: Order[];
  timestamp: Date;
}

/** Order book snapshot */
export interface OrderBookSnapshot {
  symbol: string;
  timestamp: Date;
  bids: PriceLevel[];
  asks: PriceLevel[];
  sequence: number;
}

/** Trade/print from order book */
export interface OrderBookTrade {
  symbol: string;
  timestamp: Date;
  price: number;
  quantity: number;
  side: Side;
  liquidity: LiquidityFlag;
  makerOrderId: string;
  takerOrderId: string;
}

/**
 * L2 Order Book with price-time priority matching
 */
export class OrderBook {
  private bids: Map<number, PriceLevel> = new Map();
  private asks: Map<number, PriceLevel> = new Map();
  private orders: Map<string, Order> = new Map();
  private sequence: number = 0;
  private lastUpdate: Date = new Date();

  constructor(
    public readonly symbol: string,
    public readonly tickSize: number = 0.01,
    public readonly lotSize: number = 100,
  ) {}

  /** Add order to book */
  addOrder(order: Order): boolean {
    if (
      order.status !== OrderStatus.New &&
      order.status !== OrderStatus.PartiallyFilled
    ) {
      return false;
    }

    this.orders.set(order.id, order);
    const price = this.getOrderPrice(order);
    if (price === undefined) {
      return false; // Market orders not added to book
    }

    const side = order.side;
    const book = side === Side.Buy ? this.bids : this.asks;

    let level = book.get(price);
    if (!level) {
      level = {
        price,
        totalQuantity: 0,
        orders: [],
        timestamp: new Date(),
      };
      book.set(price, level);
    }

    // Price-time priority: append to end
    level.orders.push(order);
    level.totalQuantity += order.quantity - order.filledQuantity;
    level.timestamp = new Date();
    this.sequence++;
    this.lastUpdate = new Date();

    return true;
  }

  /** Remove order from book */
  removeOrder(orderId: string): Order | undefined {
    const order = this.orders.get(orderId);
    if (!order) {
      return undefined;
    }

    const price = this.getOrderPrice(order);
    if (price === undefined) {
      this.orders.delete(orderId);
      return order;
    }

    const side = order.side;
    const book = side === Side.Buy ? this.bids : this.asks;
    const level = book.get(price);

    if (level) {
      const index = level.orders.findIndex((o) => o.id === orderId);
      if (index >= 0) {
        level.orders.splice(index, 1);
        level.totalQuantity -= order.quantity - order.filledQuantity;
        if (level.orders.length === 0) {
          book.delete(price);
        }
      }
    }

    this.orders.delete(orderId);
    this.sequence++;
    this.lastUpdate = new Date();

    return order;
  }

  /** Update order quantity (for partial fills) */
  updateOrderQuantity(
    orderId: string,
    filledQuantity: number,
    fillPrice: number,
  ): boolean {
    const order = this.orders.get(orderId);
    if (!order) {
      return false;
    }

    const remainingBefore = order.quantity - order.filledQuantity;
    order.filledQuantity += filledQuantity;
    order.avgFillPrice =
      (order.avgFillPrice * (order.filledQuantity - filledQuantity) +
        fillPrice * filledQuantity) /
      order.filledQuantity;
    order.updatedAt = new Date();

    if (order.filledQuantity >= order.quantity) {
      order.status = OrderStatus.Filled;
    } else {
      order.status = OrderStatus.PartiallyFilled;
    }

    const price = this.getOrderPrice(order);
    if (price !== undefined) {
      const side = order.side;
      const book = side === Side.Buy ? this.bids : this.asks;
      const level = book.get(price);
      if (level) {
        level.totalQuantity -= filledQuantity;
      }
    }

    this.sequence++;
    this.lastUpdate = new Date();
    return true;
  }

  /** Get order price from order type */
  private getOrderPrice(order: Order): number | undefined {
    switch (order.orderType.type) {
      case "Limit":
        return order.orderType.price;
      case "StopLimit":
        return order.orderType.limitPrice;
      default:
        return undefined; // Market, Stop orders not on book
    }
  }

  /** Match incoming marketable order against book */
  matchOrder(order: Order): Fill[] {
    const fills: Fill[] = [];
    const side = order.side;
    const oppositeBook = side === Side.Buy ? this.asks : this.bids;
    const isBuy = side === Side.Buy;

    // Get price levels in priority order
    const prices = Array.from(oppositeBook.keys()).sort((a, b) =>
      isBuy ? a - b : b - a,
    );

    for (const price of prices) {
      if (this.isOrderFullyFilled(order)) {
        break;
      }

      if (!this.isPriceMatch(order, price, isBuy)) {
        continue;
      }

      const level = oppositeBook.get(price);
      if (!level || level.orders.length === 0) {
        continue;
      }

      // Match against orders at this price level (FIFO)
      for (const makerOrder of level.orders) {
        if (this.isOrderFullyFilled(order)) {
          break;
        }
        if (
          makerOrder.status === OrderStatus.Filled ||
          makerOrder.status === OrderStatus.Cancelled
        ) {
          continue;
        }

        const availableQuantity = Math.min(
          order.quantity - order.filledQuantity,
          makerOrder.quantity - makerOrder.filledQuantity,
        );

        if (availableQuantity <= 0) {
          continue;
        }

        // Create fill
        const fill: Fill = {
          id: this.generateFillId(),
          orderId: order.id,
          symbol: this.symbol,
          side: order.side,
          quantity: availableQuantity,
          price: price,
          commission: 0, // Will be calculated by transaction cost model
          timestamp: new Date(),
          liquidity:
            order.side === Side.Buy ? LiquidityFlag.Taker : LiquidityFlag.Maker,
        };

        // Update both orders
        if (this.orders.has(order.id)) {
          this.updateOrderQuantity(order.id, availableQuantity, price);
        } else {
          const prevFilled = order.filledQuantity;
          order.filledQuantity += availableQuantity;
          order.avgFillPrice =
            (order.avgFillPrice * prevFilled + price * availableQuantity) /
            order.filledQuantity;
          order.status =
            order.filledQuantity >= order.quantity
              ? OrderStatus.Filled
              : OrderStatus.PartiallyFilled;
          order.updatedAt = new Date();
        }
        this.updateOrderQuantity(makerOrder.id, availableQuantity, price);

        fills.push(fill);
      }

      // Clean up empty levels
      if (level && level.orders.length === 0) {
        oppositeBook.delete(price);
      }
    }

    this.sequence++;
    this.lastUpdate = new Date();
    return fills;
  }

  /** Check if order is fully filled */
  private isOrderFullyFilled(order: Order): boolean {
    return order.filledQuantity >= order.quantity;
  }

  /** Check if order price matches level price */
  private isPriceMatch(
    order: Order,
    levelPrice: number,
    isBuy: boolean,
  ): boolean {
    const orderPrice = this.getOrderPrice(order);
    if (orderPrice === undefined) {
      // Market orders match any price
      return true;
    }
    return isBuy ? levelPrice <= orderPrice : levelPrice >= orderPrice;
  }

  /** Generate unique fill ID */
  private generateFillId(): string {
    return `${this.symbol}-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`;
  }

  /** Get best bid */
  getBestBid(): PriceLevel | undefined {
    const prices = Array.from(this.bids.keys()).sort((a, b) => b - a);
    for (const price of prices) {
      const level = this.bids.get(price);
      if (level && level.orders.length > 0) {
        return level;
      }
    }
    return undefined;
  }

  /** Get best ask */
  getBestAsk(): PriceLevel | undefined {
    const prices = Array.from(this.asks.keys()).sort((a, b) => a - b);
    for (const price of prices) {
      const level = this.asks.get(price);
      if (level && level.orders.length > 0) {
        return level;
      }
    }
    return undefined;
  }

  /** Get mid price */
  getMidPrice(): number | undefined {
    const bid = this.getBestBid();
    const ask = this.getBestAsk();
    if (bid && ask) {
      return (bid.price + ask.price) / 2;
    }
    return bid?.price ?? ask?.price;
  }

  /** Get spread */
  getSpread(): number | undefined {
    const bid = this.getBestBid();
    const ask = this.getBestAsk();
    if (bid && ask) {
      return ask.price - bid.price;
    }
    return undefined;
  }

  /** Get depth at price level */
  getDepth(price: number, side: Side): number {
    const book = side === Side.Buy ? this.bids : this.asks;
    return book.get(price)?.totalQuantity ?? 0;
  }

  /** Get total depth on side */
  getTotalDepth(side: Side): number {
    const book = side === Side.Buy ? this.bids : this.asks;
    let total = 0;
    for (const level of book.values()) {
      total += level.totalQuantity;
    }
    return total;
  }

  /** Get order book snapshot */
  getSnapshot(depth: number = 10): OrderBookSnapshot {
    const bidPrices = Array.from(this.bids.keys())
      .sort((a, b) => b - a)
      .slice(0, depth);
    const askPrices = Array.from(this.asks.keys())
      .sort((a, b) => a - b)
      .slice(0, depth);

    return {
      symbol: this.symbol,
      timestamp: this.lastUpdate,
      bids: bidPrices.map((p) => this.bids.get(p)!).filter(Boolean),
      asks: askPrices.map((p) => this.asks.get(p)!).filter(Boolean),
      sequence: this.sequence,
    };
  }

  /** Get all orders */
  getOrders(): Order[] {
    return Array.from(this.orders.values());
  }

  /** Get order by ID */
  getOrder(orderId: string): Order | undefined {
    return this.orders.get(orderId);
  }

  /** Check if book is empty */
  isEmpty(): boolean {
    return this.bids.size === 0 && this.asks.size === 0;
  }

  /** Clear book */
  clear(): void {
    this.bids.clear();
    this.asks.clear();
    this.orders.clear();
    this.sequence = 0;
    this.lastUpdate = new Date();
  }

  /** Convert to MarketSnapshot for execution models */
  toMarketSnapshot(): MarketSnapshot {
    const bid = this.getBestBid();
    const ask = this.getBestAsk();
    const mid = this.getMidPrice();

    return {
      timestamp: this.lastUpdate,
      symbol: this.symbol,
      bid: bid?.price,
      ask: ask?.price,
      last: mid,
      bidSize: bid?.totalQuantity,
      askSize: ask?.totalQuantity,
      volume: undefined, // Would need trade history
      vwap: mid,
    };
  }
}

/**
 * Multi-symbol Order Book Manager
 */
export class OrderBookManager {
  private books: Map<string, OrderBook> = new Map();
  private defaultTickSize: number = 0.01;
  private defaultLotSize: number = 100;

  constructor(defaultTickSize: number = 0.01, defaultLotSize: number = 100) {
    this.defaultTickSize = defaultTickSize;
    this.defaultLotSize = defaultLotSize;
  }

  /** Get or create order book for symbol */
  getBook(symbol: string): OrderBook {
    let book = this.books.get(symbol);
    if (!book) {
      book = new OrderBook(symbol, this.defaultTickSize, this.defaultLotSize);
      this.books.set(symbol, book);
    }
    return book;
  }

  /** Get book if exists */
  getBookIfExists(symbol: string): OrderBook | undefined {
    return this.books.get(symbol);
  }

  /** Remove book */
  removeBook(symbol: string): boolean {
    return this.books.delete(symbol);
  }

  /** Add order to appropriate book */
  addOrder(order: Order): boolean {
    const book = this.getBook(order.symbol);
    return book.addOrder(order);
  }

  /** Match order against book */
  matchOrder(order: Order): Fill[] {
    const book = this.books.get(order.symbol);
    if (!book) {
      return [];
    }
    return book.matchOrder(order);
  }

  /** Get all symbols */
  getSymbols(): string[] {
    return Array.from(this.books.keys());
  }

  /** Get all books */
  getBooks(): Map<string, OrderBook> {
    return new Map(this.books);
  }

  /** Clear all books */
  clear(): void {
    for (const book of this.books.values()) {
      book.clear();
    }
    this.books.clear();
  }

  /** Get snapshots for all books */
  getAllSnapshots(depth: number = 10): OrderBookSnapshot[] {
    const snapshots: OrderBookSnapshot[] = [];
    for (const book of this.books.values()) {
      if (!book.isEmpty()) {
        snapshots.push(book.getSnapshot(depth));
      }
    }
    return snapshots;
  }
}

/**
 * Order Book Builder for creating books from market data
 */
export class OrderBookBuilder {
  private book: OrderBook;
  private trades: OrderBookTrade[] = [];

  constructor(symbol: string, tickSize: number = 0.01, lotSize: number = 100) {
    this.book = new OrderBook(symbol, tickSize, lotSize);
  }

  /** Add bid level */
  addBid(price: number, quantity: number, orders: Order[] = []): this {
    for (const order of orders) {
      if (
        order.side === Side.Buy &&
        order.orderType.type === "Limit" &&
        order.orderType.price === price
      ) {
        this.book.addOrder(order);
      }
    }
    // Add synthetic orders if needed
    return this;
  }

  /** Add ask level */
  addAsk(price: number, quantity: number, orders: Order[] = []): this {
    for (const order of orders) {
      if (
        order.side === Side.Sell &&
        order.orderType.type === "Limit" &&
        order.orderType.price === price
      ) {
        this.book.addOrder(order);
      }
    }
    return this;
  }

  /** Add trade */
  addTrade(trade: OrderBookTrade): this {
    this.trades.push(trade);
    return this;
  }

  build(): { book: OrderBook; trades: OrderBookTrade[] } {
    return { book: this.book, trades: this.trades };
  }
}
