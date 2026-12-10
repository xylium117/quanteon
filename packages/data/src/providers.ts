/**
 * @quanteon/data - Market Data Providers
 *
 * Implements 7 providers matching qdata:
 * - provider-yahoo (Yahoo Finance, free, no key)
 * - provider-binance (Binance public, free, no key)
 * - provider-coinbase (Coinbase public, free, no key)
 * - provider-alpha_vantage (Alpha Vantage, 5 req/min free, API key)
 * - provider-polygon (Polygon.io, 5 req/min free, API key)
 * - provider-twelve_data (Twelve Data, 800 req/min free, API key)
 * - mock (Mock provider for testing)
 */

import * as fs from "node:fs";
import * as path from "node:path";
import { DataFrequency, MarketBar, MarketQuote, MarketTick } from "./types";
import { DataQuery, DataSourceAdapter, RawNormalizers } from "./unification";
import { SyntheticDataGenerator } from "./synthetic";

const ENV_KEY_CACHE = new Map<string, string>();
let envLoaded = false;

/** Load key=value pairs from .env into cache (and process.env if unset) */
export function loadDotEnv(startDir: string = process.cwd()): void {
  if (envLoaded) return;
  envLoaded = true;

  let dir = path.resolve(startDir);
  for (let depth = 0; depth < 5; depth++) {
    const candidate = path.join(dir, ".env");
    if (fs.existsSync(candidate)) {
      const content = fs.readFileSync(candidate, "utf8");
      for (const rawLine of content.split(/\r?\n/)) {
        const line = rawLine.trim();
        if (!line || line.startsWith("#")) continue;
        const eqIdx = line.indexOf("=");
        if (eqIdx <= 0) continue;
        const key = line.slice(0, eqIdx).trim();
        let val = line.slice(eqIdx + 1).trim();
        if (
          (val.startsWith('"') && val.endsWith('"')) ||
          (val.startsWith("'") && val.endsWith("'"))
        ) {
          val = val.slice(1, -1);
        }
        if (key && val) {
          ENV_KEY_CACHE.set(key, val);
          if (!process.env[key]) {
            process.env[key] = val;
          }
        }
      }
      break;
    }
    const parent = path.dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
}

export function resolveProviderApiKey(
  explicitKey: string | undefined,
  envNames: string[],
): string | undefined {
  if (explicitKey) return explicitKey;
  for (const name of envNames) {
    const v = process.env[name];
    if (v) return v;
  }
  loadDotEnv();
  for (const name of envNames) {
    const v = process.env[name] ?? ENV_KEY_CACHE.get(name);
    if (v) return v;
  }
  return undefined;
}

export type ProviderType =
  | "yahoo"
  | "binance"
  | "coinbase"
  | "alpha_vantage"
  | "polygon"
  | "twelve_data"
  | "mock";

export type FetchLike = (
  input: string | URL,
  init?: RequestInit,
) => Promise<{
  ok: boolean;
  status: number;
  statusText: string;
  json: () => Promise<any>;
  text: () => Promise<string>;
}>;

export interface ProviderConfig {
  apiKey?: string;
  baseUrl?: string;
  priority?: number;
  requestsPerMinute?: number;
  maxRetries?: number;
  frequency?: DataFrequency;
  fetchFn?: FetchLike;
  seed?: number;
}

/** Sliding-window rate limiter */
export class RateLimiter {
  private timestamps: number[] = [];
  private readonly maxPerMinute: number;

  constructor(maxPerMinute: number) {
    this.maxPerMinute = Math.max(1, maxPerMinute);
  }

  async acquire(): Promise<void> {
    const now = Date.now();
    const windowStart = now - 60_000;
    this.timestamps = this.timestamps.filter((t) => t > windowStart);

    if (this.timestamps.length >= this.maxPerMinute) {
      const oldest = this.timestamps[0]!;
      const waitMs = Math.max(1, oldest + 60_000 - now);
      await new Promise((resolve) => setTimeout(resolve, waitMs));
      return this.acquire();
    }
    this.timestamps.push(now);
  }
}

abstract class BaseHttpProvider implements DataSourceAdapter {
  abstract readonly name: string;
  readonly priority: number;
  protected readonly config: ProviderConfig;
  protected readonly fetchFn: FetchLike;
  protected readonly rateLimiter: RateLimiter;

  constructor(config: ProviderConfig = {}, defaultRpm = 60) {
    this.config = config;
    this.priority = config.priority ?? 10;
    this.fetchFn =
      config.fetchFn ?? ((url, init) => globalThis.fetch(url, init) as any);
    this.rateLimiter = new RateLimiter(config.requestsPerMinute ?? defaultRpm);
  }

  protected async fetchJson<T>(url: string): Promise<T> {
    const maxRetries = this.config.maxRetries ?? 2;
    let lastError: unknown;

    for (let attempt = 0; attempt <= maxRetries; attempt++) {
      await this.rateLimiter.acquire();
      try {
        const res = await this.fetchFn(url, {
          headers: { Accept: "application/json" },
        });
        if (res.ok) {
          return (await res.json()) as T;
        }
        if (res.status === 429 || res.status >= 500) {
          lastError = new Error(
            `${this.name} HTTP ${res.status}: ${res.statusText}`,
          );
          await new Promise((r) => setTimeout(r, 50 * (attempt + 1)));
          continue;
        }
        throw new Error(`${this.name} HTTP ${res.status}: ${res.statusText}`);
      } catch (err) {
        lastError = err;
        if (attempt === maxRetries) break;
      }
    }
    throw lastError instanceof Error
      ? lastError
      : new Error(`${this.name} request failed`);
  }
}

/** 1. Yahoo Finance Provider (free, no API key) */
export class YahooFinanceProvider extends BaseHttpProvider {
  readonly name = "yahoo";

  constructor(config: ProviderConfig = {}) {
    super(config, 120);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const base =
      this.config.baseUrl ?? "https://query1.finance.yahoo.com/v8/finance/chart";
    const p1 = Math.floor(query.startDate.getTime() / 1000);
    const p2 = Math.floor(query.endDate.getTime() / 1000);
    const interval = this.mapInterval(this.config.frequency ?? "Daily");
    const url = `${base}/${encodeURIComponent(query.symbol)}?period1=${p1}&period2=${p2}&interval=${interval}`;

    const data = await this.fetchJson<any>(url);
    const result = data?.chart?.result?.[0];
    if (!result) return [];

    const timestamps: number[] = result.timestamp ?? [];
    const quote = result.indicators?.quote?.[0] ?? {};
    const bars: MarketBar[] = [];

    for (let i = 0; i < timestamps.length; i++) {
      const o = quote.open?.[i];
      const h = quote.high?.[i];
      const l = quote.low?.[i];
      const c = quote.close?.[i];
      const v = quote.volume?.[i] ?? 0;
      if (o == null || h == null || l == null || c == null) continue;
      bars.push({
        symbol: query.symbol,
        timestamp: new Date(timestamps[i]! * 1000),
        open: Number(o),
        high: Number(h),
        low: Number(l),
        close: Number(c),
        volume: Number(v),
        source: this.name,
      });
    }
    return query.limit ? bars.slice(0, query.limit) : bars;
  }

  private mapInterval(freq: DataFrequency): string {
    switch (freq) {
      case "Minute":
        return "1m";
      case "Hour":
        return "1h";
      default:
        return "1d";
    }
  }
}

/** 2. Binance Public Provider (free, no API key) */
export class BinanceProvider extends BaseHttpProvider {
  readonly name = "binance";

  constructor(config: ProviderConfig = {}) {
    super(config, 1200);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const base = this.config.baseUrl ?? "https://api.binance.com";
    const interval = this.mapInterval(this.config.frequency ?? "Daily");
    const startMs = query.startDate.getTime();
    const endMs = query.endDate.getTime();
    const limit = query.limit ?? 500;
    const url = `${base}/api/v3/klines?symbol=${encodeURIComponent(query.symbol)}&interval=${interval}&startTime=${startMs}&endTime=${endMs}&limit=${limit}`;

    const rows = await this.fetchJson<any[]>(url);
    if (!Array.isArray(rows)) return [];
    return rows.map((r) => RawNormalizers.fromBinanceKline(query.symbol, r));
  }

  async fetchTicks(query: DataQuery): Promise<MarketTick[]> {
    const base = this.config.baseUrl ?? "https://api.binance.com";
    const limit = query.limit ?? 500;
    const url = `${base}/api/v3/trades?symbol=${encodeURIComponent(query.symbol)}&limit=${limit}`;
    const rows = await this.fetchJson<any[]>(url);
    if (!Array.isArray(rows)) return [];
    return rows.map((r) => ({
      symbol: query.symbol,
      timestamp: new Date(r.time),
      price: Number(r.price),
      size: Number(r.qty),
      side: r.isBuyerMaker ? "Sell" : "Buy",
      tradeId: String(r.id),
      venue: "binance",
      source: this.name,
    }));
  }

  async fetchQuotes(query: DataQuery): Promise<MarketQuote[]> {
    const base = this.config.baseUrl ?? "https://api.binance.com";
    const url = `${base}/api/v3/ticker/bookTicker?symbol=${encodeURIComponent(query.symbol)}`;
    const r = await this.fetchJson<any>(url);
    if (!r || r.bidPrice === undefined) return [];
    return [
      {
        symbol: query.symbol,
        timestamp: new Date(),
        bid: Number(r.bidPrice),
        bidSize: Number(r.bidQty ?? 0),
        ask: Number(r.askPrice),
        askSize: Number(r.askQty ?? 0),
        venue: "binance",
        source: this.name,
      },
    ];
  }

  private mapInterval(freq: DataFrequency): string {
    switch (freq) {
      case "Second":
        return "1s";
      case "Minute":
        return "1m";
      case "Hour":
        return "1h";
      default:
        return "1d";
    }
  }
}

/** 3. Coinbase Public Provider (free, no API key) */
export class CoinbaseProvider extends BaseHttpProvider {
  readonly name = "coinbase";

  constructor(config: ProviderConfig = {}) {
    super(config, 600);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const base = this.config.baseUrl ?? "https://api.exchange.coinbase.com";
    const granularity = this.mapGranularity(this.config.frequency ?? "Daily");
    const url = `${base}/products/${encodeURIComponent(query.symbol)}/candles?start=${query.startDate.toISOString()}&end=${query.endDate.toISOString()}&granularity=${granularity}`;

    // Coinbase returns [time, low, high, open, close, volume] descending
    const rows = await this.fetchJson<number[][]>(url);
    if (!Array.isArray(rows)) return [];
    const bars = rows
      .map((r) => ({
        symbol: query.symbol,
        timestamp: new Date((r[0] ?? 0) * 1000),
        low: Number(r[1] ?? 0),
        high: Number(r[2] ?? 0),
        open: Number(r[3] ?? 0),
        close: Number(r[4] ?? 0),
        volume: Number(r[5] ?? 0),
        source: this.name,
      }))
      .sort((a, b) => a.timestamp.getTime() - b.timestamp.getTime());

    return query.limit ? bars.slice(0, query.limit) : bars;
  }

  async fetchQuotes(query: DataQuery): Promise<MarketQuote[]> {
    const base = this.config.baseUrl ?? "https://api.exchange.coinbase.com";
    const url = `${base}/products/${encodeURIComponent(query.symbol)}/ticker`;
    const r = await this.fetchJson<any>(url);
    if (!r || r.bid === undefined) return [];
    return [
      {
        symbol: query.symbol,
        timestamp: r.time ? new Date(r.time) : new Date(),
        bid: Number(r.bid),
        bidSize: Number(r.size ?? 1),
        ask: Number(r.ask),
        askSize: Number(r.size ?? 1),
        venue: "coinbase",
        source: this.name,
      },
    ];
  }

  private mapGranularity(freq: DataFrequency): number {
    switch (freq) {
      case "Minute":
        return 60;
      case "Hour":
        return 3600;
      default:
        return 86400;
    }
  }
}

/** 4. Alpha Vantage Provider (5 req/min free tier, API key required) */
export class AlphaVantageProvider extends BaseHttpProvider {
  readonly name = "alpha_vantage";

  constructor(config: ProviderConfig = {}) {
    super(config, 5);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const apiKey = resolveProviderApiKey(this.config.apiKey, [
      "ALPHA_VANTAGE_KEY",
      "ALPHA_VANTAGE_API_KEY",
    ]);
    if (!apiKey) {
      throw new Error(
        "AlphaVantageProvider requires an apiKey or ALPHA_VANTAGE_KEY in .env",
      );
    }
    const base = this.config.baseUrl ?? "https://www.alphavantage.co/query";
    const fn =
      this.config.frequency === "Minute" || this.config.frequency === "Hour"
        ? "TIME_SERIES_INTRADAY&interval=60min"
        : "TIME_SERIES_DAILY";
    const url = `${base}?function=${fn}&symbol=${encodeURIComponent(query.symbol)}&apikey=${encodeURIComponent(apiKey)}&outputsize=compact`;

    const data = await this.fetchJson<any>(url);
    const seriesKey = Object.keys(data ?? {}).find((k) =>
      k.startsWith("Time Series"),
    );
    if (!seriesKey) return [];

    const series = data[seriesKey] as Record<string, Record<string, string>>;
    const bars: MarketBar[] = [];
    for (const [tsStr, ohlcv] of Object.entries(series)) {
      const ts = new Date(tsStr);
      if (ts < query.startDate || ts > query.endDate) continue;
      bars.push({
        symbol: query.symbol,
        timestamp: ts,
        open: Number(ohlcv["1. open"] ?? 0),
        high: Number(ohlcv["2. high"] ?? 0),
        low: Number(ohlcv["3. low"] ?? 0),
        close: Number(ohlcv["4. close"] ?? 0),
        volume: Number(ohlcv["5. volume"] ?? 0),
        source: this.name,
      });
    }
    bars.sort((a, b) => a.timestamp.getTime() - b.timestamp.getTime());
    return query.limit ? bars.slice(0, query.limit) : bars;
  }
}

/** 5. Polygon.io Provider (5 req/min free tier, API key required) */
export class PolygonProvider extends BaseHttpProvider {
  readonly name = "polygon";

  constructor(config: ProviderConfig = {}) {
    super(config, 5);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const apiKey = resolveProviderApiKey(this.config.apiKey, [
      "POLYGON_KEY",
      "POLYGON_API_KEY",
    ]);
    if (!apiKey) {
      throw new Error(
        "PolygonProvider requires an apiKey or POLYGON_KEY in .env",
      );
    }
    const base = this.config.baseUrl ?? "https://api.polygon.io";
    const timespan =
      this.config.frequency === "Minute"
        ? "minute"
        : this.config.frequency === "Hour"
          ? "hour"
          : "day";
    const from = query.startDate.toISOString().slice(0, 10);
    const to = query.endDate.toISOString().slice(0, 10);
    const limit = query.limit ?? 5000;
    const url = `${base}/v2/aggs/ticker/${encodeURIComponent(query.symbol)}/range/1/${timespan}/${from}/${to}?adjusted=true&sort=asc&limit=${limit}&apiKey=${encodeURIComponent(apiKey)}`;

    const data = await this.fetchJson<any>(url);
    const results: any[] = data?.results ?? [];
    return results.map((r) => RawNormalizers.fromPolygonBar(query.symbol, r));
  }
}

/** 6. Twelve Data Provider (800 req/min free tier, API key required) */
export class TwelveDataProvider extends BaseHttpProvider {
  readonly name = "twelve_data";

  constructor(config: ProviderConfig = {}) {
    super(config, 800);
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const apiKey = resolveProviderApiKey(this.config.apiKey, [
      "TWELVE_DATA_KEY",
      "TWELVE_DATA_API_KEY",
    ]);
    if (!apiKey) {
      throw new Error(
        "TwelveDataProvider requires an apiKey or TWELVE_DATA_KEY in .env",
      );
    }
    const base = this.config.baseUrl ?? "https://api.twelvedata.com";
    const interval =
      this.config.frequency === "Minute"
        ? "1min"
        : this.config.frequency === "Hour"
          ? "1h"
          : "1day";
    const url = `${base}/time_series?symbol=${encodeURIComponent(query.symbol)}&interval=${interval}&start_date=${query.startDate.toISOString()}&end_date=${query.endDate.toISOString()}&apikey=${encodeURIComponent(apiKey)}`;

    const data = await this.fetchJson<any>(url);
    const values: any[] = data?.values ?? [];
    const bars = values
      .map((v) => ({
        symbol: query.symbol,
        timestamp: new Date(v.datetime),
        open: Number(v.open),
        high: Number(v.high),
        low: Number(v.low),
        close: Number(v.close),
        volume: Number(v.volume ?? 0),
        source: this.name,
      }))
      .sort((a, b) => a.timestamp.getTime() - b.timestamp.getTime());

    return query.limit ? bars.slice(0, query.limit) : bars;
  }
}

/** 7. Mock Provider for deterministic testing */
export class MockProvider implements DataSourceAdapter {
  readonly name = "mock";
  readonly priority: number;
  private readonly seed: number;
  private readonly frequency: DataFrequency;

  constructor(config: ProviderConfig = {}) {
    this.priority = config.priority ?? 100;
    this.seed = config.seed ?? 42;
    this.frequency = config.frequency ?? "Daily";
  }

  async fetchBars(query: DataQuery): Promise<MarketBar[]> {
    const intervalMs = this.getIntervalMs();
    const totalSteps = Math.max(
      1,
      Math.floor(
        (query.endDate.getTime() - query.startDate.getTime()) / intervalMs,
      ) + 1,
    );
    const steps = query.limit ? Math.min(totalSteps, query.limit) : totalSteps;

    const bars = SyntheticDataGenerator.generateGBM({
      symbol: query.symbol,
      startDate: query.startDate,
      steps,
      intervalMs,
      initialPrice: 100,
      mu: 0.08,
      sigma: 0.2,
      seed: this.seed,
    });
    return bars.map((b) => ({ ...b, source: this.name }));
  }

  async fetchTicks(query: DataQuery): Promise<MarketTick[]> {
    const ticks = SyntheticDataGenerator.generateHawkesTicks({
      symbol: query.symbol,
      startTime: query.startDate,
      durationMs: Math.max(
        1000,
        query.endDate.getTime() - query.startDate.getTime(),
      ),
      initialPrice: 100,
      mu: 2,
      alpha: 0.5,
      beta: 2.0,
      seed: this.seed,
    });
    const out = ticks.map((t) => ({ ...t, source: this.name }));
    return query.limit ? out.slice(0, query.limit) : out;
  }

  async fetchQuotes(query: DataQuery): Promise<MarketQuote[]> {
    const bars = await this.fetchBars({ ...query, limit: query.limit ?? 10 });
    return bars.map((b) => ({
      symbol: b.symbol,
      timestamp: b.timestamp,
      bid: b.close - 0.01,
      bidSize: 500,
      ask: b.close + 0.01,
      askSize: 500,
      venue: "mock",
      source: this.name,
    }));
  }

  private getIntervalMs(): number {
    switch (this.frequency) {
      case "Second":
        return 1000;
      case "Minute":
        return 60_000;
      case "Hour":
        return 3_600_000;
      default:
        return 86_400_000;
    }
  }
}

/** Factory for creating any of the 7 providers */
export class ProviderFactory {
  static create(
    type: ProviderType,
    config: ProviderConfig = {},
  ): DataSourceAdapter {
    switch (type) {
      case "yahoo":
        return new YahooFinanceProvider(config);
      case "binance":
        return new BinanceProvider(config);
      case "coinbase":
        return new CoinbaseProvider(config);
      case "alpha_vantage":
        return new AlphaVantageProvider(config);
      case "polygon":
        return new PolygonProvider(config);
      case "twelve_data":
        return new TwelveDataProvider(config);
      case "mock":
        return new MockProvider(config);
      default:
        throw new Error(`Unsupported provider type: ${String(type)}`);
    }
  }
}
