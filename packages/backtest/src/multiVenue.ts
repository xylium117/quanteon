/**
 * @quanteon/backtest - Multi-Asset & Multi-Venue Execution Router
 *
 * Supports:
 * - Multiple asset classes (Equity, Futures, FX, Crypto, Options, FixedIncome)
 * - Multi-currency FX conversion to portfolio base currency
 * - Per-venue order books, latencies, and maker/taker fee schedules
 * - Smart Order Routing (best-price, lowest-cost, fastest, split-liquidity, venue-pinned)
 * - Consolidated NBBO / multi-venue depth aggregation
 */

import {
  Fill,
  LiquidityFlag,
  MarketSnapshot,
  Order,
  Side,
} from "./types";
import { OrderBook } from "./orderBook";
import { FillModel, FillModelConfig } from "./fillModel";
import { VenueCalibratedParams } from "./calibration";

/** Supported asset classes */
export type AssetClass =
  | "Equity"
  | "Futures"
  | "FX"
  | "Crypto"
  | "Options"
  | "FixedIncome";

/** Asset specification for multi-asset backtesting */
export interface AssetSpec {
  symbol: string;
  assetClass: AssetClass;
  currency: string;
  tickSize: number;
  lotSize: number;
  contractMultiplier: number;
  sector?: string;
  marginRequirement?: number;
  shortable?: boolean;
  borrowRateAnnual?: number;
}

/** Venue configuration */
export interface VenueConfig {
  id: string;
  name: string;
  baseLatencyMs: number;
  latencyJitterMs: number;
  /** Maker fee in bps (negative indicates rebate) */
  makerFeeBps: number;
  /** Taker fee in bps */
  takerFeeBps: number;
  minOrderSize: number;
  maxOrderSize?: number;
  supportedAssetClasses: AssetClass[];
}

/** Smart order routing policies */
export type RoutingPolicy =
  | "best-price"
  | "lowest-cost"
  | "fastest"
  | "split-liquidity"
  | "venue-pinned";

/** Per-venue execution slice */
export interface VenueExecutionSlice {
  venueId: string;
  fills: Fill[];
  fee: number;
  latencyMs: number;
}

/** Aggregated execution report across one or more venues */
export interface RoutedExecutionReport {
  orderId: string;
  symbol: string;
  totalQuantity: number;
  totalFilled: number;
  remainingQuantity: number;
  avgFillPrice: number;
  totalFees: number;
  venueSlices: VenueExecutionSlice[];
  timestamp: Date;
}

/** Consolidated Best Bid & Offer across venues */
export interface ConsolidatedQuote {
  symbol: string;
  bestBid?: { price: number; size: number; venueId: string };
  bestAsk?: { price: number; size: number; venueId: string };
  spread?: number;
  timestamp: Date;
}

interface VenueState {
  config: VenueConfig;
  books: Map<string, OrderBook>;
  snapshots: Map<string, MarketSnapshot>;
  fillModel: FillModel;
  calibrated?: VenueCalibratedParams;
}

/**
 * Multi-Asset, Multi-Venue Smart Order Router
 */
export class MultiVenueRouter {
  private readonly assets: Map<string, AssetSpec> = new Map();
  private readonly venues: Map<string, VenueState> = new Map();
  private readonly fxRates: Map<string, number> = new Map([["USD", 1.0]]);
  private readonly baseCurrency: string;

  constructor(baseCurrency: string = "USD") {
    this.baseCurrency = baseCurrency;
    this.fxRates.set(baseCurrency, 1.0);
  }

  /** Register an asset specification */
  registerAsset(spec: AssetSpec): void {
    this.assets.set(spec.symbol, spec);
  }

  /** Get asset specification (returns equity default if unregistered) */
  getAsset(symbol: string): AssetSpec {
    return (
      this.assets.get(symbol) ?? {
        symbol,
        assetClass: "Equity",
        currency: this.baseCurrency,
        tickSize: 0.01,
        lotSize: 1,
        contractMultiplier: 1,
        shortable: true,
      }
    );
  }

  /** Set FX rate from currency -> baseCurrency */
  setFxRate(currency: string, rateToBase: number): void {
    if (rateToBase <= 0) {
      throw new Error(`FX rate must be positive for ${currency}`);
    }
    this.fxRates.set(currency, rateToBase);
  }

  /** Convert amount in currency to baseCurrency */
  convertToBase(amount: number, currency: string): number {
    const rate = this.fxRates.get(currency) ?? 1.0;
    return amount * rate;
  }

  /** Register a trading venue */
  registerVenue(
    config: VenueConfig,
    fillModelOverrides: Partial<FillModelConfig> = {},
    calibrated?: VenueCalibratedParams,
  ): void {
    const fillModel = new FillModel({
      baseLatencyMs: config.baseLatencyMs,
      latencyJitterMs: config.latencyJitterMs,
      ...fillModelOverrides,
    });
    this.venues.set(config.id, {
      config,
      books: new Map(),
      snapshots: new Map(),
      fillModel,
      calibrated,
    });
  }

  /** Update top-of-book quote for a symbol on a venue */
  updateQuote(
    venueId: string,
    symbol: string,
    bid: number,
    bidSize: number,
    ask: number,
    askSize: number,
    timestamp: Date = new Date(),
  ): void {
    const venue = this.venues.get(venueId);
    if (!venue) {
      throw new Error(`Unknown venue: ${venueId}`);
    }

    const asset = this.getAsset(symbol);
    let book = venue.books.get(symbol);
    if (!book) {
      book = new OrderBook(symbol, asset.tickSize, asset.lotSize);
      venue.books.set(symbol, book);
    }

    const snapshot: MarketSnapshot = {
      symbol,
      timestamp,
      bid,
      bidSize,
      ask,
      askSize,
      last: (bid + ask) / 2,
      volume: bidSize + askSize,
    };
    venue.snapshots.set(symbol, snapshot);
  }

  /** Get consolidated NBBO across all registered venues for a symbol */
  getConsolidatedQuote(symbol: string): ConsolidatedQuote {
    let bestBid: { price: number; size: number; venueId: string } | undefined;
    let bestAsk: { price: number; size: number; venueId: string } | undefined;
    let latestTs = new Date(0);

    for (const [venueId, state] of this.venues) {
      const snap = state.snapshots.get(symbol);
      if (!snap) continue;
      if (snap.timestamp > latestTs) latestTs = snap.timestamp;

      if (snap.bid !== undefined && snap.bidSize !== undefined) {
        if (!bestBid || snap.bid > bestBid.price) {
          bestBid = { price: snap.bid, size: snap.bidSize, venueId };
        }
      }
      if (snap.ask !== undefined && snap.askSize !== undefined) {
        if (!bestAsk || snap.ask < bestAsk.price) {
          bestAsk = { price: snap.ask, size: snap.askSize, venueId };
        }
      }
    }

    return {
      symbol,
      bestBid,
      bestAsk,
      spread:
        bestBid && bestAsk ? Math.max(0, bestAsk.price - bestBid.price) : undefined,
      timestamp: latestTs,
    };
  }

  /**
   * Route and execute an order across eligible venues according to RoutingPolicy.
   */
  routeAndExecute(
    order: Order,
    policy: RoutingPolicy = "best-price",
    preferredVenue?: string,
  ): RoutedExecutionReport {
    const asset = this.getAsset(order.symbol);
    const eligible = this.getEligibleVenues(order, asset, policy, preferredVenue);

    if (eligible.length === 0) {
      return {
        orderId: order.id,
        symbol: order.symbol,
        totalQuantity: order.quantity,
        totalFilled: 0,
        remainingQuantity: order.quantity,
        avgFillPrice: 0,
        totalFees: 0,
        venueSlices: [],
        timestamp: order.createdAt,
      };
    }

    const sorted = this.rankVenues(eligible, order, policy);
    const venueSlices: VenueExecutionSlice[] = [];
    let remaining = order.quantity - order.filledQuantity;
    let totalNotional = 0;
    let totalFilled = 0;
    let totalFees = 0;

    const maxVenues = policy === "split-liquidity" ? sorted.length : 1;

    for (let i = 0; i < Math.min(maxVenues, sorted.length) && remaining > 0; i++) {
      const venue = sorted[i]!;
      const snap = venue.snapshots.get(order.symbol);
      if (!snap) continue;

      const availableAtTouch =
        order.side === Side.Buy
          ? (snap.askSize ?? remaining)
          : (snap.bidSize ?? remaining);

      const sliceQty =
        policy === "split-liquidity"
          ? Math.min(remaining, Math.max(venue.config.minOrderSize, availableAtTouch))
          : remaining;

      if (sliceQty < venue.config.minOrderSize) continue;

      const sliceOrder: Order = {
        ...order,
        quantity: sliceQty,
        filledQuantity: 0,
      };

      const book = venue.books.get(order.symbol);
      if (book) {
        venue.fillModel.setOrderBook(book);
      }
      const fillResult = venue.fillModel.simulateFill(sliceOrder, snap);
      if (fillResult.fills.length === 0) continue;

      let sliceFee = 0;
      let sliceFilled = 0;
      for (const fill of fillResult.fills) {
        const feeBps =
          fill.liquidity === LiquidityFlag.Maker
            ? venue.config.makerFeeBps
            : venue.config.takerFeeBps;
        const notionalBase = this.convertToBase(
          fill.price * fill.quantity * asset.contractMultiplier,
          asset.currency,
        );
        const fillFee = (notionalBase * feeBps) / 10000;
        fill.commission = fillFee;
        sliceFee += fillFee;
        sliceFilled += fill.quantity;
        totalNotional += fill.price * fill.quantity;
      }

      totalFilled += sliceFilled;
      totalFees += sliceFee;
      remaining -= sliceFilled;

      venueSlices.push({
        venueId: venue.config.id,
        fills: fillResult.fills,
        fee: sliceFee,
        latencyMs: fillResult.latencyMs,
      });
    }

    return {
      orderId: order.id,
      symbol: order.symbol,
      totalQuantity: order.quantity,
      totalFilled,
      remainingQuantity: Math.max(0, order.quantity - totalFilled),
      avgFillPrice: totalFilled > 0 ? totalNotional / totalFilled : 0,
      totalFees,
      venueSlices,
      timestamp: order.updatedAt,
    };
  }

  private getEligibleVenues(
    order: Order,
    asset: AssetSpec,
    policy: RoutingPolicy,
    preferredVenue?: string,
  ): VenueState[] {
    const list: VenueState[] = [];
    for (const state of this.venues.values()) {
      if (policy === "venue-pinned" && preferredVenue && state.config.id !== preferredVenue) {
        continue;
      }
      if (!state.config.supportedAssetClasses.includes(asset.assetClass)) {
        continue;
      }
      if (!state.snapshots.has(order.symbol)) {
        continue;
      }
      if (
        state.config.maxOrderSize !== undefined &&
        order.quantity > state.config.maxOrderSize &&
        policy !== "split-liquidity"
      ) {
        continue;
      }
      list.push(state);
    }
    return list;
  }

  private rankVenues(
    venues: VenueState[],
    order: Order,
    policy: RoutingPolicy,
  ): VenueState[] {
    return [...venues].sort((a, b) => {
      if (policy === "fastest") {
        return a.config.baseLatencyMs - b.config.baseLatencyMs;
      }

      const snapA = a.snapshots.get(order.symbol)!;
      const snapB = b.snapshots.get(order.symbol)!;
      const priceA =
        order.side === Side.Buy
          ? (snapA.ask ?? snapA.last ?? Infinity)
          : (snapA.bid ?? snapA.last ?? 0);
      const priceB =
        order.side === Side.Buy
          ? (snapB.ask ?? snapB.last ?? Infinity)
          : (snapB.bid ?? snapB.last ?? 0);

      if (policy === "lowest-cost") {
        const feeSign = order.side === Side.Buy ? 1 : -1;
        const effA = priceA * (1 + (feeSign * a.config.takerFeeBps) / 10000);
        const effB = priceB * (1 + (feeSign * b.config.takerFeeBps) / 10000);
        return order.side === Side.Buy ? effA - effB : effB - effA;
      }

      // best-price / split-liquidity / venue-pinned
      return order.side === Side.Buy ? priceA - priceB : priceB - priceA;
    });
  }
}
