/**
 * @quanteon/data - 3.1 Multi-Source Unification
 *
 * Unifies heterogeneous market data providers (Yahoo, Polygon, Binance, Coinbase, CSV/JSON)
 * into canonical MarketBar, MarketTick, and MarketQuote streams with symbol mapping,
 * priority-based failover, and deterministic timestamp deduplication.
 */

import { MarketBar, MarketQuote, MarketTick, TradeSide } from "./types";

export interface DataQuery {
  symbol: string;
  startDate: Date;
  endDate: Date;
  limit?: number;
}

/** Adapter interface implemented by all data providers */
export interface DataSourceAdapter {
  readonly name: string;
  readonly priority: number;
  fetchBars?(query: DataQuery): Promise<MarketBar[]>;
  fetchTicks?(query: DataQuery): Promise<MarketTick[]>;
  fetchQuotes?(query: DataQuery): Promise<MarketQuote[]>;
}

/** Symbol mapping table: canonical symbol -> provider-specific symbol */
export type SymbolMap = Record<string, Record<string, string>>;

/** Normalizers for raw vendor payloads */
export const RawNormalizers = {
  fromPolygonBar(symbol: string, raw: { t: number; o: number; h: number; l: number; c: number; v: number; vw?: number; n?: number }): MarketBar {
    return {
      symbol,
      timestamp: new Date(raw.t),
      open: raw.o,
      high: raw.h,
      low: raw.l,
      close: raw.c,
      volume: raw.v,
      vwap: raw.vw,
      trades: raw.n,
      source: "polygon",
    };
  },

  fromBinanceKline(symbol: string, raw: [number, string, string, string, string, string]): MarketBar {
    return {
      symbol,
      timestamp: new Date(raw[0]),
      open: Number(raw[1]),
      high: Number(raw[2]),
      low: Number(raw[3]),
      close: Number(raw[4]),
      volume: Number(raw[5]),
      source: "binance",
    };
  },

  fromCsvRow(symbol: string, row: Record<string, string>, source = "csv"): MarketBar {
    return {
      symbol,
      timestamp: new Date(row["timestamp"] ?? row["date"] ?? row["Date"] ?? 0),
      open: Number(row["open"] ?? row["Open"] ?? 0),
      high: Number(row["high"] ?? row["High"] ?? 0),
      low: Number(row["low"] ?? row["Low"] ?? 0),
      close: Number(row["close"] ?? row["Close"] ?? 0),
      volume: Number(row["volume"] ?? row["Volume"] ?? 0),
      source,
    };
  },

  fromRawTick(
    symbol: string,
    raw: { ts: number | string | Date; price: number; size: number; side?: string; venue?: string; id?: string },
    source = "custom",
  ): MarketTick {
    const sideStr = (raw.side ?? "").toLowerCase();
    const side: TradeSide =
      sideStr === "buy" || sideStr === "b"
        ? "Buy"
        : sideStr === "sell" || sideStr === "s"
          ? "Sell"
          : "Unknown";
    return {
      symbol,
      timestamp: raw.ts instanceof Date ? raw.ts : new Date(raw.ts),
      price: raw.price,
      size: raw.size,
      side,
      venue: raw.venue,
      tradeId: raw.id,
      source,
    };
  },
};

/** In-memory data source adapter for testing and local replay */
export class InMemoryDataSource implements DataSourceAdapter {
  readonly name: string;
  readonly priority: number;
  private bars: Map<string, MarketBar[]> = new Map();
  private ticks: Map<string, MarketTick[]> = new Map();
  private quotes: Map<string, MarketQuote[]> = new Map();

  constructor(name: string, priority = 10) {
    this.name = name;
    this.priority = priority;
  }

  addBars(symbol: string, bars: MarketBar[]): void {
    const existing = this.bars.get(symbol) ?? [];
    existing.push(...bars.map((b) => ({ ...b, source: b.source ?? this.name })));
    this.bars.set(symbol, existing);
  }

  addTicks(symbol: string, ticks: MarketTick[]): void {
    const existing = this.ticks.get(symbol) ?? [];
    existing.push(...ticks.map((t) => ({ ...t, source: t.source ?? this.name })));
    this.ticks.set(symbol, existing);
  }

  addQuotes(symbol: string, quotes: MarketQuote[]): void {
    const existing = this.quotes.get(symbol) ?? [];
    existing.push(...quotes.map((q) => ({ ...q, source: q.source ?? this.name })));
    this.quotes.set(symbol, existing);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const list = this.bars.get(query.symbol) ?? [];
    const filtered = list.filter(
      (b) => b.timestamp >= query.startDate && b.timestamp <= query.endDate,
    );
    return query.limit ? filtered.slice(0, query.limit) : filtered;
  }

  async fetchTicks(query: DataQuery): Promise<MarketTick[]> {
    const list = this.ticks.get(query.symbol) ?? [];
    const filtered = list.filter(
      (t) => t.timestamp >= query.startDate && t.timestamp <= query.endDate,
    );
    return query.limit ? filtered.slice(0, query.limit) : filtered;
  }

  async fetchQuotes(query: DataQuery): Promise<MarketQuote[]> {
    const list = this.quotes.get(query.symbol) ?? [];
    const filtered = list.filter(
      (q) => q.timestamp >= query.startDate && q.timestamp <= query.endDate,
    );
    return query.limit ? filtered.slice(0, query.limit) : filtered;
  }
}

/**
 * Multi-Source Market Data Unifier
 */
export class MarketDataUnifier {
  private adapters: DataSourceAdapter[] = [];
  private symbolMap: SymbolMap = {};

  registerAdapter(adapter: DataSourceAdapter): void {
    this.adapters.push(adapter);
    this.adapters.sort((a, b) => a.priority - b.priority);
  }

  setSymbolMapping(canonicalSymbol: string, providerSymbols: Record<string, string>): void {
    this.symbolMap[canonicalSymbol] = {
      ...(this.symbolMap[canonicalSymbol] ?? {}),
      ...providerSymbols,
    };
  }

  resolveProviderSymbol(canonicalSymbol: string, providerName: string): string {
    return this.symbolMap[canonicalSymbol]?.[providerName] ?? canonicalSymbol;
  }

  /**
   * Fetch and merge bars across all adapters with priority-based deduplication
   * (lower priority number wins on identical timestamps).
   */
  async fetchUnifiedBars(query: DataQuery): Promise<MarketBar[]> {
    const byTs = new Map<number, MarketBar>();

    // Iterate in reverse priority so higher-priority (smaller number) overwrites
    for (let i = this.adapters.length - 1; i >= 0; i--) {
      const adapter = this.adapters[i]!;
      if (!adapter.fetchBars) continue;
      const mappedSymbol = this.resolveProviderSymbol(query.symbol, adapter.name);
      try {
        const bars = await adapter.fetchBars({ ...query, symbol: mappedSymbol });
        for (const bar of bars) {
          const ts = bar.timestamp.getTime();
          byTs.set(ts, { ...bar, symbol: query.symbol });
        }
      } catch {
        // Failover: skip failing adapter
      }
    }

    return Array.from(byTs.entries())
      .sort((a, b) => a[0] - b[0])
      .map(([, bar]) => bar);
  }

  /**
   * Fetch and merge ticks across all adapters sorted chronologically.
   */
  async fetchUnifiedTicks(query: DataQuery): Promise<MarketTick[]> {
    const all: MarketTick[] = [];
    for (const adapter of this.adapters) {
      if (!adapter.fetchTicks) continue;
      const mappedSymbol = this.resolveProviderSymbol(query.symbol, adapter.name);
      try {
        const ticks = await adapter.fetchTicks({ ...query, symbol: mappedSymbol });
        for (const tick of ticks) {
          all.push({ ...tick, symbol: query.symbol });
        }
      } catch {
        // Failover
      }
    }
    return all.sort((a, b) => a.timestamp.getTime() - b.timestamp.getTime());
  }

  /**
   * Fetch and merge quotes across all adapters sorted chronologically.
   */
  async fetchUnifiedQuotes(query: DataQuery): Promise<MarketQuote[]> {
    const all: MarketQuote[] = [];
    for (const adapter of this.adapters) {
      if (!adapter.fetchQuotes) continue;
      const mappedSymbol = this.resolveProviderSymbol(query.symbol, adapter.name);
      try {
        const quotes = await adapter.fetchQuotes({ ...query, symbol: mappedSymbol });
        for (const quote of quotes) {
          all.push({ ...quote, symbol: query.symbol });
        }
      } catch {
        // Failover
      }
    }
    return all.sort((a, b) => a.timestamp.getTime() - b.timestamp.getTime());
  }
}
