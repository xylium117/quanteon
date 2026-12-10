/**
 * @quanteon/data - Canonical Market & Alternative Data Types
 */

export type AssetClass =
  | "Equity"
  | "Futures"
  | "FX"
  | "Crypto"
  | "Options"
  | "FixedIncome";

export type DataFrequency =
  | "Tick"
  | "Second"
  | "Minute"
  | "Hour"
  | "Daily";

export type TradeSide = "Buy" | "Sell" | "Unknown";

/** Canonical OHLCV bar */
export interface MarketBar {
  symbol: string;
  timestamp: Date;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  vwap?: number;
  trades?: number;
  source?: string;
}

/** Canonical trade tick */
export interface MarketTick {
  symbol: string;
  timestamp: Date;
  price: number;
  size: number;
  side: TradeSide;
  venue?: string;
  tradeId?: string;
  conditions?: string[];
  source?: string;
}

/** Canonical L1 top-of-book quote */
export interface MarketQuote {
  symbol: string;
  timestamp: Date;
  bid: number;
  bidSize: number;
  ask: number;
  askSize: number;
  venue?: string;
  source?: string;
}

/** Corporate action record */
export interface CorporateActionRecord {
  symbol: string;
  effectiveDate: Date;
  type: "Split" | "Dividend";
  /** Split factor (e.g. 2.0 for 2-for-1) or dividend per share */
  value: number;
}

/** Alternative data observation with bitemporal timestamps */
export interface AltDataRecord {
  id: string;
  symbol: string;
  category: "Sentiment" | "News" | "Macro" | "OnChain" | "Satellite" | "Custom";
  /** When the underlying event occurred */
  eventTime: Date;
  /** Point-in-time when the data became publicly/systematically available (prevents look-ahead) */
  asOfTime: Date;
  value: number;
  confidence?: number;
  source: string;
  metadata?: Record<string, string | number>;
}

/** Data quality / cleaning report */
export interface CleaningReport {
  inputCount: number;
  outputCount: number;
  removedOutliers: number;
  removedCrossedQuotes: number;
  removedStaleQuotes: number;
  removedDuplicates: number;
  filledMissingBars: number;
}
