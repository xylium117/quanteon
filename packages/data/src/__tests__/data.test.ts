import * as fs from "node:fs/promises";
import * as os from "node:os";
import * as path from "node:path";
import { describe, expect, it } from "vitest";
import {
  AlternativeDataFusion,
  BuiltinFeatures,
  DuckDBStorage,
  FeatureStore,
  FetchLike,
  InMemoryDataSource,
  MarketBar,
  MarketDataUnifier,
  MarketQuote,
  MarketTick,
  MicrostructureCleaner,
  ProviderFactory,
  RawNormalizers,
  StorageFactory,
  SyntheticDataGenerator,
} from "../index";

describe("3.1 Multi-Source Unification", () => {
  it("normalizes vendor payloads and merges bars with priority & failover", async () => {
    const polygonBar = RawNormalizers.fromPolygonBar("BTC-USD", {
      t: new Date("2025-01-01T00:00:00Z").getTime(),
      o: 90000,
      h: 91000,
      l: 89500,
      c: 90500,
      v: 100,
    });
    const binanceBar = RawNormalizers.fromBinanceKline("BTCUSDT", [
      new Date("2025-01-01T00:00:00Z").getTime(),
      "90000",
      "91200",
      "89000",
      "90600",
      "120",
    ]);

    expect(polygonBar.source).toBe("polygon");
    expect(binanceBar.close).toBe(90600);

    const primary = new InMemoryDataSource("polygon", 1);
    const secondary = new InMemoryDataSource("binance", 2);

    primary.addBars("BTC-USD", [polygonBar]);
    secondary.addBars("BTCUSDT", [
      binanceBar,
      {
        symbol: "BTCUSDT",
        timestamp: new Date("2025-01-01T01:00:00Z"),
        open: 90600,
        high: 91500,
        low: 90400,
        close: 91200,
        volume: 80,
      },
    ]);

    const unifier = new MarketDataUnifier();
    unifier.registerAdapter(secondary);
    unifier.registerAdapter(primary);
    unifier.setSymbolMapping("BTC-USD", {
      polygon: "BTC-USD",
      binance: "BTCUSDT",
    });

    const unified = await unifier.fetchUnifiedBars({
      symbol: "BTC-USD",
      startDate: new Date("2025-01-01T00:00:00Z"),
      endDate: new Date("2025-01-01T02:00:00Z"),
    });

    expect(unified).toHaveLength(2);
    // Priority 1 (polygon) wins at 00:00
    expect(unified[0]?.close).toBe(90500);
    expect(unified[0]?.symbol).toBe("BTC-USD");
    // Secondary fills 01:00
    expect(unified[1]?.close).toBe(91200);
  });
});

describe("3.2 Microstructure Cleaning", () => {
  it("filters bad ticks with Brownlees-Gallo, cleans quotes, and classifies Lee-Ready trades", () => {
    const cleaner = new MicrostructureCleaner();
    const base = new Date("2025-01-01T14:30:00Z").getTime();

    const ticks: MarketTick[] = Array.from({ length: 15 }, (_, i) => ({
      symbol: "AAPL",
      timestamp: new Date(base + i * 1000),
      price: i === 7 ? 500 : 150 + (i % 2) * 0.02, // massive outlier at i=7
      size: 100,
      side: "Unknown" as const,
    }));

    const { ticks: cleanedTicks, report } = cleaner.cleanTicks(ticks, {
      windowHalfSize: 5,
      thresholdMultiplier: 4,
    });

    expect(report.removedOutliers).toBe(1);
    expect(cleanedTicks).toHaveLength(14);

    const quotes: MarketQuote[] = [
      { symbol: "AAPL", timestamp: new Date(base), bid: 150.0, bidSize: 100, ask: 150.04, askSize: 100 },
      { symbol: "AAPL", timestamp: new Date(base + 1000), bid: 150.05, bidSize: 100, ask: 150.02, askSize: 100 }, // crossed
    ];
    const { quotes: cleanedQuotes, report: qReport } = cleaner.cleanQuotes(quotes);
    expect(qReport.removedCrossedQuotes).toBe(1);
    expect(cleanedQuotes).toHaveLength(1);

    const classified = cleaner.classifyTradesLeeReady(
      [
        { symbol: "AAPL", timestamp: new Date(base + 100), price: 150.04, size: 50, side: "Unknown" },
        { symbol: "AAPL", timestamp: new Date(base + 200), price: 150.0, size: 50, side: "Unknown" },
      ],
      cleanedQuotes,
    );
    expect(classified[0]?.side).toBe("Buy");
    expect(classified[1]?.side).toBe("Sell");
  });

  it("forward-fills missing bars and backward-adjusts for splits", () => {
    const cleaner = new MicrostructureCleaner();
    const t0 = new Date("2025-01-01T00:00:00Z").getTime();
    const day = 86_400_000;

    const bars: MarketBar[] = [
      { symbol: "NVDA", timestamp: new Date(t0), open: 200, high: 205, low: 198, close: 202, volume: 1000 },
      { symbol: "NVDA", timestamp: new Date(t0 + 2 * day), open: 101, high: 104, low: 100, close: 103, volume: 2000 },
    ];

    const { bars: filled, filledCount } = cleaner.fillMissingBars(bars, day);
    expect(filledCount).toBe(1);
    expect(filled).toHaveLength(3);
    expect(filled[1]?.close).toBe(202);
    expect(filled[1]?.volume).toBe(0);

    const adjusted = cleaner.adjustForCorporateActions(filled, [
      { symbol: "NVDA", effectiveDate: new Date(t0 + 2 * day), type: "Split", value: 2 },
    ]);
    expect(adjusted[0]?.close).toBeCloseTo(101, 6);
    expect(adjusted[2]?.close).toBeCloseTo(103, 6);
  });
});

describe("3.3 Alternative Data Fusion", () => {
  it("prevents look-ahead bias with bitemporal asOfTime and computes z-scores", () => {
    const fusion = new AlternativeDataFusion();
    const t1 = new Date("2025-01-01T10:00:00Z");
    const t2 = new Date("2025-01-01T12:00:00Z");

    fusion.ingest([
      {
        id: "s1",
        symbol: "AAPL",
        category: "Sentiment",
        eventTime: new Date("2025-01-01T09:00:00Z"),
        asOfTime: t1,
        value: 0.8,
        source: "news",
      },
      {
        id: "s2",
        symbol: "AAPL",
        category: "Sentiment",
        eventTime: new Date("2025-01-01T09:30:00Z"),
        asOfTime: t2, // Not available yet at 11:00!
        value: -0.9,
        source: "news",
      },
      {
        id: "s3",
        symbol: "MSFT",
        category: "Sentiment",
        eventTime: new Date("2025-01-01T09:00:00Z"),
        asOfTime: t1,
        value: 0.2,
        source: "news",
      },
    ]);

    const tQuery = new Date("2025-01-01T11:00:00Z");
    const aaplAt11 = fusion.aggregateDecayedSignal("AAPL", "Sentiment", tQuery);
    expect(aaplAt11).toBeCloseTo(0.8, 6);

    const zScores = fusion.computeCrossSectionalZScores(
      ["AAPL", "MSFT"],
      "Sentiment",
      tQuery,
    );
    expect(zScores.get("AAPL")!).toBeGreaterThan(0);
    expect(zScores.get("MSFT")!).toBeLessThan(0);
  });
});

describe("3.4 Synthetic Data Generation", () => {
  it("generates deterministic GBM, Heston, Merton, Hawkes, and block-bootstrapped data", () => {
    const startDate = new Date("2025-01-01T00:00:00Z");
    const gbm1 = SyntheticDataGenerator.generateGBM({
      symbol: "SPY",
      startDate,
      steps: 50,
      intervalMs: 86_400_000,
      initialPrice: 500,
      mu: 0.08,
      sigma: 0.15,
      seed: 123,
    });
    const gbm2 = SyntheticDataGenerator.generateGBM({
      symbol: "SPY",
      startDate,
      steps: 50,
      intervalMs: 86_400_000,
      initialPrice: 500,
      mu: 0.08,
      sigma: 0.15,
      seed: 123,
    });
    expect(gbm1).toHaveLength(50);
    expect(gbm1[49]?.close).toBe(gbm2[49]?.close);

    const heston = SyntheticDataGenerator.generateHeston({
      symbol: "SPY",
      startDate,
      steps: 30,
      intervalMs: 86_400_000,
      initialPrice: 500,
      mu: 0.05,
      sigma: 0.2,
      v0: 0.04,
      kappa: 2.0,
      theta: 0.04,
      xi: 0.3,
      rho: -0.7,
      seed: 7,
    });
    expect(heston).toHaveLength(30);
    expect(heston.every((b) => b.high >= b.low && b.close > 0)).toBe(true);

    const merton = SyntheticDataGenerator.generateMertonJumpDiffusion({
      symbol: "BTC",
      startDate,
      steps: 30,
      intervalMs: 86_400_000,
      initialPrice: 50_000,
      mu: 0.1,
      sigma: 0.5,
      jumpIntensity: 5,
      jumpMean: -0.02,
      jumpStd: 0.05,
      seed: 9,
    });
    expect(merton).toHaveLength(30);

    const hawkes = SyntheticDataGenerator.generateHawkesTicks({
      symbol: "AAPL",
      startTime: startDate,
      durationMs: 10_000,
      initialPrice: 150,
      mu: 2.0,
      alpha: 0.8,
      beta: 2.0,
      seed: 11,
    });
    expect(hawkes.length).toBeGreaterThan(0);

    const boot = SyntheticDataGenerator.blockBootstrapBars(gbm1, 40, 5, 99);
    expect(boot).toHaveLength(40);
  });
});

describe("3.5 Feature Store", () => {
  it("computes and retrieves point-in-time features without look-ahead", () => {
    const bars = SyntheticDataGenerator.generateGBM({
      symbol: "AAPL",
      startDate: new Date("2025-01-01T00:00:00Z"),
      steps: 40,
      intervalMs: 86_400_000,
      initialPrice: 100,
      mu: 0.1,
      sigma: 0.2,
      seed: 42,
    });

    const store = new FeatureStore();
    store.registerFeature(BuiltinFeatures.logReturn(1));
    store.registerFeature(BuiltinFeatures.realizedVolatility(10));
    store.registerFeature(BuiltinFeatures.rollingVWAP(10));
    store.registerFeature(BuiltinFeatures.rollingZScore(10));
    store.registerFeature(BuiltinFeatures.rsi(14));

    const stored = store.computeAndStore(bars);
    expect(stored).toBeGreaterThan(100);

    const pit = store.getFeaturesAsOf("AAPL", bars[25]!.timestamp);
    expect(pit["log_return_1"]).toBeDefined();
    expect(pit["realized_vol_10"]).toBeGreaterThan(0);
    expect(pit["vwap_10"]).toBeGreaterThan(0);
    expect(pit["rsi_14"]).toBeGreaterThanOrEqual(0);
    expect(pit["rsi_14"]).toBeLessThanOrEqual(100);

    // Querying before any data returns empty
    const early = store.getFeaturesAsOf("AAPL", new Date("2024-12-31T00:00:00Z"));
    expect(Object.keys(early)).toHaveLength(0);
  });
});

describe("Market Data Providers (Yahoo, Binance, Coinbase, AlphaVantage, Polygon, TwelveData, Mock)", () => {
  const startDate = new Date("2025-01-01T00:00:00Z");
  const endDate = new Date("2025-01-05T00:00:00Z");

  it("creates and executes all 7 providers via ProviderFactory", async () => {
    const mockFetch = (payload: unknown): FetchLike => async () => ({
      ok: true,
      status: 200,
      statusText: "OK",
      json: async () => payload,
      text: async () => JSON.stringify(payload),
    });

    const yahoo = ProviderFactory.create("yahoo", {
      fetchFn: mockFetch({
        chart: {
          result: [
            {
              timestamp: [1735689600],
              indicators: {
                quote: [{ open: [250], high: [255], low: [248], close: [253], volume: [1000000] }],
              },
            },
          ],
        },
      }),
    });
    const yBars = await yahoo.fetchBars!({ symbol: "AAPL", startDate, endDate });
    expect(yBars).toHaveLength(1);
    expect(yBars[0]?.close).toBe(253);

    const binance = ProviderFactory.create("binance", {
      fetchFn: mockFetch([[1735689600000, "90000", "91000", "89500", "90500", "150"]]),
    });
    const bBars = await binance.fetchBars!({ symbol: "BTCUSDT", startDate, endDate });
    expect(bBars[0]?.close).toBe(90500);

    const coinbase = ProviderFactory.create("coinbase", {
      fetchFn: mockFetch([[1735689600, 89500, 91000, 90000, 90400, 120]]),
    });
    const cBars = await coinbase.fetchBars!({ symbol: "BTC-USD", startDate, endDate });
    expect(cBars[0]?.close).toBe(90400);

    const av = ProviderFactory.create("alpha_vantage", {
      apiKey: "test-key",
      fetchFn: mockFetch({
        "Time Series (Daily)": {
          "2025-01-02": {
            "1. open": "100",
            "2. high": "105",
            "3. low": "99",
            "4. close": "104",
            "5. volume": "50000",
          },
        },
      }),
    });
    const avBars = await av.fetchBars!({ symbol: "MSFT", startDate, endDate });
    expect(avBars[0]?.close).toBe(104);

    const polygon = ProviderFactory.create("polygon", {
      apiKey: "test-key",
      fetchFn: mockFetch({
        results: [{ t: 1735689600000, o: 400, h: 405, l: 398, c: 403, v: 20000 }],
      }),
    });
    const pBars = await polygon.fetchBars!({ symbol: "NVDA", startDate, endDate });
    expect(pBars[0]?.close).toBe(403);

    const twelve = ProviderFactory.create("twelve_data", {
      apiKey: "test-key",
      fetchFn: mockFetch({
        values: [{ datetime: "2025-01-02", open: "150", high: "155", low: "149", close: "154", volume: "30000" }],
      }),
    });
    const tBars = await twelve.fetchBars!({ symbol: "GOOGL", startDate, endDate });
    expect(tBars[0]?.close).toBe(154);

    const mock = ProviderFactory.create("mock", { seed: 7 });
    const mBars = await mock.fetchBars!({ symbol: "SPY", startDate, endDate, limit: 3 });
    expect(mBars).toHaveLength(3);
    const mQuotes = await mock.fetchQuotes!({ symbol: "SPY", startDate, endDate, limit: 2 });
    expect(mQuotes).toHaveLength(2);

    // Verify .env key resolution without explicit apiKey
    const prevKey = process.env.ALPHA_VANTAGE_KEY;
    process.env.ALPHA_VANTAGE_KEY ??= "test-env-key";
    try {
      const avFromEnv = ProviderFactory.create("alpha_vantage", {
        fetchFn: mockFetch({
          "Time Series (Daily)": {
            "2025-01-02": { "1. open": "10", "2. high": "11", "4. close": "10.5", "3. low": "9", "5. volume": "100" },
          },
        }),
      });
      const envBars = await avFromEnv.fetchBars!({ symbol: "AAPL", startDate, endDate });
      expect(envBars[0]?.close).toBe(10.5);
    } finally {
      if (prevKey === undefined) delete process.env.ALPHA_VANTAGE_KEY;
      else process.env.ALPHA_VANTAGE_KEY = prevKey;
    }
  });
});

describe("Time-Series Storage Backends (Memory, Parquet, DuckDB)", () => {
  const sampleBars: MarketBar[] = [
    { symbol: "AAPL", timestamp: new Date("2025-01-01T00:00:00Z"), open: 100, high: 105, low: 99, close: 104, volume: 1000 },
    { symbol: "AAPL", timestamp: new Date("2025-01-02T00:00:00Z"), open: 104, high: 108, low: 103, close: 107, volume: 1500 },
    { symbol: "MSFT", timestamp: new Date("2025-01-01T00:00:00Z"), open: 200, high: 205, low: 198, close: 202, volume: 800 },
  ];

  it("writes and reads from memory storage", async () => {
    const mem = StorageFactory.create("memory");
    await mem.writeBars(sampleBars);
    const aapl = await mem.readBars({ symbol: "AAPL" });
    expect(aapl).toHaveLength(2);
    expect((await mem.listSymbols())).toEqual(["AAPL", "MSFT"]);
    const stats = await mem.getStats();
    expect(stats.barCount).toBe(3);
  });

  it("writes and reads partitioned columnar files from parquet storage", async () => {
    const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), "quanteon-parquet-"));
    try {
      const parquet = StorageFactory.create("parquet", { baseDir: tmpDir });
      await parquet.writeBars(sampleBars);
      const aapl = await parquet.readBars({
        symbol: "AAPL",
        startDate: new Date("2025-01-02T00:00:00Z"),
        endDate: new Date("2025-01-02T23:59:59Z"),
      });
      expect(aapl).toHaveLength(1);
      expect(aapl[0]?.close).toBe(107);
      expect((await parquet.getStats()).barCount).toBe(3);
    } finally {
      await fs.rm(tmpDir, { recursive: true, force: true });
    }
  });

  it("writes, reads, and runs OLAP SQL queries on duckdb storage", async () => {
    const duckdb = StorageFactory.create("duckdb") as DuckDBStorage;
    await duckdb.writeBars(sampleBars);
    const agg = await duckdb.querySQL(
      "SELECT symbol, COUNT(*) AS cnt, AVG(close) AS avg_close, SUM(volume) AS total_vol FROM bars GROUP BY symbol ORDER BY symbol ASC",
    );
    expect(agg).toHaveLength(2);
    expect(agg[0]?.["symbol"]).toBe("AAPL");
    expect(agg[0]?.["cnt"]).toBe(2);
    expect(agg[0]?.["avg_close"]).toBeCloseTo(105.5, 6);
    expect(agg[0]?.["total_vol"]).toBe(2500);
  });
});
