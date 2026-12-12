import { describe, expect, it } from "vitest";
import {
  AlmgrenChrissModel,
  BacktestEngine,
  BacktestEngineBuilder,
  BacktestId,
  CombinatorialPurgedCV,
  CorporateActionType,
  createLimitOrder,
  createMarketOrder,
  DataFrequency,
  DEFAULT_BACKTEST_CONFIG,
  EventEngine,
  EventPriority,
  ExecutionModelType,
  FillModel,
  MarketEvent,
  MarketSimulator,
  MultiVenueRouter,
  OrderBook,
  OrderStatus,
  PortfolioManager,
  PurgedKFoldValidator,
  runBacktest,
  Side,
  SquareRootModel,
  Strategy,
  StrategyContext,
  VenueCostCalibrator,
  VenueObservation,
  WalkForwardValidator,
} from "../index";

describe("EventEngine (Binary Min-Heap)", () => {
  it("orders events deterministically by timestamp, priority, and sequence", () => {
    const engine = new EventEngine();
    const t1 = new Date("2025-01-01T10:00:00Z");
    const t2 = new Date("2025-01-01T10:01:00Z");

    engine.scheduleEvent(
      { type: "Tick", symbol: "AAPL", timestamp: t2, price: 102, volume: 10 },
      EventPriority.IMMEDIATE,
    );
    engine.scheduleEvent(
      { type: "Tick", symbol: "AAPL", timestamp: t1, price: 100, volume: 10 },
      EventPriority.LOW,
    );
    engine.scheduleEvent(
      { type: "Tick", symbol: "AAPL", timestamp: t1, price: 101, volume: 10 },
      EventPriority.HIGH,
    );
    engine.scheduleEvent(
      { type: "Tick", symbol: "AAPL", timestamp: t1, price: 99, volume: 10 },
      EventPriority.HIGH,
    );

    const prices: number[] = [];
    while (engine.hasEvents()) {
      const evt = engine.nextEvent();
      if (evt && evt.type === "Tick") prices.push(evt.price);
    }

    // t1 HIGH (seq 2: 101), t1 HIGH (seq 3: 99), t1 LOW (100), t2 IMMEDIATE (102)
    expect(prices).toEqual([101, 99, 100, 102]);
  });

  it("handles 100,000 events rapidly with O(log N) heap", () => {
    const engine = new EventEngine({ maxEvents: 200_000 });
    const base = new Date("2025-01-01T00:00:00Z").getTime();

    const start = performance.now();
    for (let i = 0; i < 100_000; i++) {
      engine.scheduleEvent({
        type: "Tick",
        symbol: "SPY",
        timestamp: new Date(base + ((i * 7919) % 100_000)),
        price: 500,
        volume: 100,
      });
    }
    let prevTs = -Infinity;
    while (engine.hasEvents()) {
      const evt = engine.nextEvent()!;
      expect(evt.timestamp.getTime()).toBeGreaterThanOrEqual(prevTs);
      prevTs = evt.timestamp.getTime();
    }
    const elapsed = performance.now() - start;
    expect(elapsed).toBeLessThan(5000);
  });
});

describe("OrderBook & FillModel", () => {
  it("matches aggressive limit orders with price-time priority", () => {
    const book = new OrderBook("AAPL", 0.01, 1);
    const id = BacktestId.new();

    const ask1 = createLimitOrder(id, "AAPL", Side.Sell, 100, 150.0);
    const ask2 = createLimitOrder(id, "AAPL", Side.Sell, 50, 150.5);
    book.addOrder(ask1);
    book.addOrder(ask2);

    expect(book.getBestAsk()?.price).toBe(150.0);

    const buy = createLimitOrder(id, "AAPL", Side.Buy, 120, 150.5);
    const trades = book.matchOrder(buy);

    expect(trades).toHaveLength(2);
    expect(trades[0]?.price).toBe(150.0);
    expect(trades[0]?.quantity).toBe(100);
    expect(trades[1]?.price).toBe(150.5);
    expect(trades[1]?.quantity).toBe(20);
  });

  it("simulates market order fills with FillModel", () => {
    const fillModel = new FillModel({
      baseLatencyMs: 2,
      latencyJitterMs: 0,
      partialFillProbability: 0,
      adverseSelection: false,
    });
    const order = createMarketOrder(BacktestId.new(), "MSFT", Side.Buy, 100);
    const result = fillModel.simulateFill(order, {
      symbol: "MSFT",
      timestamp: new Date("2025-01-01T15:00:00Z"),
      bid: 399.9,
      ask: 400.1,
      bidSize: 500,
      askSize: 500,
      last: 400.0,
      volume: 10_000,
    });

    expect(result.fills).toHaveLength(1);
    expect(result.fills[0]?.quantity).toBe(100);
    expect(result.fills[0]?.price).toBe(400.1);
    expect(result.remainingQuantity).toBe(0);
  });
});

describe("TransactionCostModels & Per-Venue Calibration", () => {
  it("computes Almgren-Chriss optimal execution schedule conserving total shares", () => {
    const model = new AlmgrenChrissModel({
      permanentImpact: 0.0001,
      temporaryImpact: 0.001,
      riskAversion: 1e-6,
      initialHoldings: 10_000,
      numPeriods: 10,
      timeHorizon: 1,
      dailyVolume: 1_000_000,
      volatility: 0.02,
    });
    const schedule = model.computeOptimalTrajectory();
    const totalTraded = schedule.tradeSizes.reduce(
      (a: number, b: number) => a + b,
      0,
    );
    expect(schedule.tradeSizes).toHaveLength(10);
    expect(totalTraded).toBeCloseTo(10_000, 4);
    expect(schedule.expectedCost).toBeGreaterThan(0);
  });

  it("calibrates square-root and Almgren-Chriss parameters per venue", () => {
    const trueAlpha = 0.25;
    const trueBeta = 0.5;
    const obs: VenueObservation[] = [];

    for (let i = 1; i <= 15; i++) {
      const orderSize = i * 2000;
      const dailyVolume = 1_000_000;
      const volatility = 0.02;
      const spreadBps = 4;
      const impactBps =
        0.5 * spreadBps +
        trueAlpha *
          volatility *
          Math.pow(orderSize / dailyVolume, trueBeta) *
          10000;

      obs.push({
        venue: "NASDAQ",
        symbol: "AAPL",
        timestamp: new Date(2025, 0, i),
        orderSize,
        dailyVolume,
        volatility,
        spreadBps,
        realizedImpactBps: impactBps,
        durationSeconds: 300,
        makerFeeBps: -0.2,
        takerFeeBps: 0.3,
      });
    }

    const calibrator = new VenueCostCalibrator();
    const calibrated = calibrator.calibrateVenue("NASDAQ", obs);

    expect(calibrated.sampleCount).toBe(15);
    expect(calibrated.squareRoot.alpha).toBeCloseTo(trueAlpha, 2);
    expect(calibrated.squareRoot.beta).toBeCloseTo(trueBeta, 2);
    expect(calibrated.rSquared).toBeGreaterThan(0.99);
    expect(calibrated.rmseBps).toBeLessThan(0.01);
    expect(calibrated.makerFeeBps).toBeCloseTo(-0.2, 5);
    expect(calibrated.takerFeeBps).toBeCloseTo(0.3, 5);

    const composite = calibrator.createModelForVenue(calibrated);
    expect(composite).toBeDefined();
  });
});

describe("MultiVenueRouter (Multi-Asset & Multi-Venue)", () => {
  it("routes across venues for best-price, lowest-cost, fastest, and split-liquidity", () => {
    const router = new MultiVenueRouter("USD");
    router.registerAsset({
      symbol: "ES",
      assetClass: "Futures",
      currency: "USD",
      tickSize: 0.25,
      lotSize: 1,
      contractMultiplier: 50,
    });
    router.registerAsset({
      symbol: "EUR_ASSET",
      assetClass: "Equity",
      currency: "EUR",
      tickSize: 0.01,
      lotSize: 1,
      contractMultiplier: 1,
    });
    router.setFxRate("EUR", 1.1);

    router.registerVenue({
      id: "VENUE_A",
      name: "Venue A",
      baseLatencyMs: 5,
      latencyJitterMs: 0,
      makerFeeBps: -0.1,
      takerFeeBps: 3.0,
      minOrderSize: 1,
      supportedAssetClasses: ["Equity", "Futures"],
    });
    router.registerVenue({
      id: "VENUE_B",
      name: "Venue B",
      baseLatencyMs: 1,
      latencyJitterMs: 0,
      makerFeeBps: 0.0,
      takerFeeBps: 0.5,
      minOrderSize: 1,
      supportedAssetClasses: ["Equity", "Futures"],
    });

    const ts = new Date("2025-01-02T14:30:00Z");
    router.updateQuote("VENUE_A", "ES", 5000.0, 10, 5000.25, 5, ts);
    router.updateQuote("VENUE_B", "ES", 4999.75, 10, 5000.5, 10, ts);

    const nbbo = router.getConsolidatedQuote("ES");
    expect(nbbo.bestBid?.price).toBe(5000.0);
    expect(nbbo.bestBid?.venueId).toBe("VENUE_A");
    expect(nbbo.bestAsk?.price).toBe(5000.25);
    expect(nbbo.bestAsk?.venueId).toBe("VENUE_A");

    // Split liquidity sweeps VENUE_A (5) then VENUE_B (5)
    const order = createMarketOrder(BacktestId.new(), "ES", Side.Buy, 8);
    const report = router.routeAndExecute(order, "split-liquidity");
    expect(report.totalFilled).toBe(8);
    expect(report.venueSlices).toHaveLength(2);
    expect(report.venueSlices[0]?.venueId).toBe("VENUE_A");
    expect(report.venueSlices[0]?.fills.reduce((s, f) => s + f.quantity, 0)).toBe(5);
    expect(report.venueSlices[1]?.venueId).toBe("VENUE_B");
    expect(report.venueSlices[1]?.fills.reduce((s, f) => s + f.quantity, 0)).toBe(3);

    // FX conversion check
    expect(router.convertToBase(100, "EUR")).toBeCloseTo(110, 6);
  });
});

describe("BacktestEngine, PortfolioManager & Validation", () => {
  it("runs deterministic backtest with historical data, corporate actions, and risk limits", async () => {
    const t0 = new Date("2025-01-02T15:00:00Z");
    const t1 = new Date("2025-01-03T15:00:00Z");
    const t2 = new Date("2025-01-04T15:00:00Z");
    const t3 = new Date("2025-01-05T15:00:00Z");

    const marketData: MarketEvent[] = [
      {
        type: "Tick",
        symbol: "AAPL",
        timestamp: t0,
        price: 100,
        volume: 10_000,
      },
      {
        type: "Tick",
        symbol: "AAPL",
        timestamp: t1,
        price: 110,
        volume: 10_000,
      },
      {
        type: "CorporateAction",
        symbol: "AAPL",
        timestamp: t2,
        actionType: CorporateActionType.Split,
        ratio: 2,
      },
      {
        type: "Tick",
        symbol: "AAPL",
        timestamp: t3,
        price: 60,
        volume: 10_000,
      },
    ];

    let bought = false;
    const fillsReceived: number[] = [];
    const strategy: Strategy = {
      name: "BuyAndHoldSplitTest",
      onData: async (event, ctx: StrategyContext) => {
        if (!bought && event.type === "Tick" && event.price === 100) {
          bought = true;
          ctx.placeOrder(
            createMarketOrder(BacktestId.new(), "AAPL", Side.Buy, 100),
          );
        }
      },
      onFill: (fill) => {
        fillsReceived.push(fill.quantity);
      },
    };

    const result = await runBacktest(
      strategy,
      {
        ...DEFAULT_BACKTEST_CONFIG,
        startDate: t0,
        endDate: t3,
        initialCapital: 100_000,
        symbols: ["AAPL"],
        dataFrequency: DataFrequency.Daily,
        enableShorting: false,
      },
      {
        marketData,
        marketSimulator: {
          enableSlippage: false,
          extendedHours: true,
          fillModel: {
            baseLatencyMs: 0,
            latencyJitterMs: 0,
            partialFillProbability: 0,
            minPartialFillRatio: 1,
            queueModel: "price-time",
            adverseSelection: false,
            adverseSelectionAlpha: 0,
            trackQueuePosition: false,
          },
        },
      },
    );

    expect(fillsReceived).toEqual([100]);
    expect(result.equityCurve.length).toBe(4);
    // Bought 100 @ 100 -> split 2:1 => 200 shares @ 60 = 12,000 + ~90,000 cash = ~102,000
    expect(result.metrics.totalReturn).toBeGreaterThan(0.01);
  });

  it("enforces shorting and position limits in PortfolioManager", () => {
    const pm = new PortfolioManager(100_000);
    const cfg = {
      ...DEFAULT_BACKTEST_CONFIG,
      enableShorting: false,
      positionLimitPct: 0.2,
      maxLeverage: 1.0,
    };

    // Short sell should be rejected when enableShorting is false
    const shortOrder = createMarketOrder(
      BacktestId.new(),
      "AAPL",
      Side.Sell,
      10,
    );
    const shortCheck = pm.checkOrderConstraints(shortOrder, 100, cfg);
    expect(shortCheck.allowed).toBe(false);

    // Order > 20% of equity ($25,000 > $20,000) should be rejected
    const bigOrder = createMarketOrder(BacktestId.new(), "AAPL", Side.Buy, 250);
    const bigCheck = pm.checkOrderConstraints(bigOrder, 100, cfg);
    expect(bigCheck.allowed).toBe(false);

    // Order <= 20% ($15,000) should be allowed
    const okOrder = createMarketOrder(BacktestId.new(), "AAPL", Side.Buy, 150);
    const okCheck = pm.checkOrderConstraints(okOrder, 100, cfg);
    expect(okCheck.allowed).toBe(true);
  });

  it("runs WalkForwardValidator and PurgedKFoldValidator", async () => {
    const baseConfig = {
      ...DEFAULT_BACKTEST_CONFIG,
      startDate: new Date("2025-01-01T00:00:00Z"),
      endDate: new Date("2025-01-20T00:00:00Z"),
      symbols: ["AAPL"],
      dataFrequency: DataFrequency.Daily,
      initialCapital: 50_000,
    };

    const makeStrategy = (): Strategy => ({
      name: "Noop",
      onData: () => {},
    });

    const wf = new WalkForwardValidator(baseConfig, makeStrategy, {
      trainWindow: 6,
      testWindow: 3,
      stepSize: 3,
      purgePeriods: 1,
      minTrainPeriods: 5,
    });
    const wfResult = await wf.run();
    expect(wfResult.windows.length).toBeGreaterThan(0);

    const dates = Array.from(
      { length: 20 },
      (_, i) => new Date(2025, 0, i + 1),
    );
    const pkf = new PurgedKFoldValidator(baseConfig, makeStrategy, dates, {
      nFolds: 4,
      purgeGap: 1,
      embargoPeriods: 1,
    });
    const pkfResult = await pkf.run();
    expect(pkfResult.folds).toHaveLength(4);

    const cpcv = new CombinatorialPurgedCV(baseConfig, makeStrategy, dates, {
      nFolds: 4,
      nTestFolds: 2,
      purgeGap: 1,
      embargoPeriods: 1,
    });
    const cpcvResult = await cpcv.run();
    expect(cpcvResult.combinations.length).toBeGreaterThan(0);
  });
});
