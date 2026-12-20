/**
 * @quanteon/backtest - Transaction Cost Models
 *
 * Implementation of Almgren-Chriss, square-root, and transient impact models.
 */

import {
  Side,
  TransactionCostModel,
  MarketSnapshot,
  Order,
  Fill,
} from "./types";

/** Almgren-Chriss model parameters */
export interface AlmgrenChrissParams {
  /** Permanent impact coefficient */
  permanentImpact: number;
  /** Temporary impact coefficient */
  temporaryImpact: number;
  /** Risk aversion parameter */
  riskAversion: number;
  /** Time horizon (in trading days) */
  timeHorizon: number;
  /** Number of trading periods */
  numPeriods: number;
  /** Initial holdings */
  initialHoldings: number;
  /** Asset volatility (daily) */
  volatility: number;
  /** Average daily volume */
  dailyVolume: number;
}

/** Square-root model parameters */
export interface SquareRootParams {
  /** Impact coefficient */
  alpha: number;
  /** Participation rate exponent */
  beta: number;
  /** Daily volume */
  dailyVolume: number;
  /** Volatility */
  volatility: number;
  /** Spread cost (bps) */
  spreadCostBps: number;
}

/** Transient impact model parameters */
export interface TransientImpactParams {
  /** Permanent impact */
  permanentImpact: number;
  /** Temporary impact decay time constant (seconds) */
  decayTime: number;
  /** Initial impact coefficient */
  initialImpact: number;
  /** Daily volume */
  dailyVolume: number;
  /** Volatility */
  volatility: number;
}

/** Generic cost model parameters */
export interface CostModelParams {
  /** Commission per share */
  commissionPerShare: number;
  /** Commission per trade */
  commissionPerTrade: number;
  /** Minimum commission */
  minCommission: number;
  /** Exchange fees per share */
  exchangeFeesPerShare: number;
  /** SEC fees (sell side only) */
  secFeeRate: number;
  /** FINRA fees per share */
  finraFeePerShare: number;
}

/** Default cost model params */
export const DEFAULT_COST_PARAMS: CostModelParams = {
  commissionPerShare: 0.005,
  commissionPerTrade: 0.0,
  minCommission: 1.0,
  exchangeFeesPerShare: 0.0002,
  secFeeRate: 0.0000278, // $27.80 per million (sell only)
  finraFeePerShare: 0.000145,
};

/** Cost breakdown */
export interface CostBreakdown {
  commission: number;
  exchangeFees: number;
  secFees: number;
  finraFees: number;
  marketImpact: number;
  spreadCost: number;
  totalCost: number;
  costBps: number;
}

/** Execution schedule from Almgren-Chriss */
export interface ExecutionSchedule {
  timePoints: number[];
  tradeSizes: number[];
  participationRates: number[];
  expectedCost: number;
  expectedShortfall: number;
}

/**
 * Transaction Cost Calculator
 */
export class TransactionCostCalculator {
  private costParams: CostModelParams;

  constructor(params: Partial<CostModelParams> = {}) {
    this.costParams = { ...DEFAULT_COST_PARAMS, ...params };
  }

  /** Calculate base commissions and fees */
  calculateBaseCosts(
    fill: Fill,
    order: Order,
  ): {
    commission: number;
    exchangeFees: number;
    secFees: number;
    finraFees: number;
  } {
    const notional = fill.price * fill.quantity;

    // Commission
    let commission = fill.quantity * this.costParams.commissionPerShare;
    commission += this.costParams.commissionPerTrade;
    commission = Math.max(commission, this.costParams.minCommission);

    // Exchange fees
    const exchangeFees = fill.quantity * this.costParams.exchangeFeesPerShare;

    // SEC fees (sell side only)
    const secFees =
      order.side === Side.Sell ? notional * this.costParams.secFeeRate : 0;

    // FINRA fees
    const finraFees = fill.quantity * this.costParams.finraFeePerShare;

    return { commission, exchangeFees, secFees, finraFees };
  }

  /** Calculate total cost breakdown for a fill */
  calculateCostBreakdown(
    fill: Fill,
    order: Order,
    marketImpact: number,
    spreadCost: number,
  ): CostBreakdown {
    const baseCosts = this.calculateBaseCosts(fill, order);
    const marketImpactCost = marketImpact * fill.quantity * fill.price;
    const totalCost =
      baseCosts.commission +
      baseCosts.exchangeFees +
      baseCosts.secFees +
      baseCosts.finraFees +
      marketImpactCost +
      spreadCost;

    const notional = fill.price * fill.quantity;
    const costBps = notional > 0 ? (totalCost / notional) * 10000 : 0;

    return {
      ...baseCosts,
      marketImpact: marketImpactCost,
      spreadCost,
      totalCost,
      costBps,
    };
  }

  /** Update cost parameters */
  updateParams(params: Partial<CostModelParams>): void {
    this.costParams = { ...this.costParams, ...params };
  }

  /** Get current parameters */
  getParams(): CostModelParams {
    return { ...this.costParams };
  }
}

/**
 * Almgren-Chriss Optimal Execution Model
 */
export class AlmgrenChrissModel {
  private params: AlmgrenChrissParams;

  constructor(params: AlmgrenChrissParams) {
    this.params = params;
  }

  /** Compute optimal execution trajectory */
  computeOptimalTrajectory(): ExecutionSchedule {
    const {
      permanentImpact,
      temporaryImpact,
      riskAversion,
      timeHorizon,
      numPeriods,
      initialHoldings,
      volatility,
      dailyVolume,
    } = this.params;

    const tau = timeHorizon / numPeriods; // Time per period
    const kappa = Math.sqrt(
      (riskAversion * volatility * volatility) / temporaryImpact,
    );
    const sinhKappaT = Math.sinh(kappa * timeHorizon);

    const timePoints: number[] = [];
    const tradeSizes: number[] = [];
    const participationRates: number[] = [];

    let remainingShares = initialHoldings;

    for (let i = 0; i < numPeriods; i++) {
      const t = i * tau;
      const tRemaining = timeHorizon - t;

      // Almgren-Chriss optimal trading rate: X_0 * kappa * cosh(kappa * (T - t)) / sinh(kappa * T)
      const rate =
        (kappa * initialHoldings * Math.cosh(kappa * tRemaining)) / sinhKappaT;
      const tradeSize = rate * tau;

      // Clamp to remaining shares
      const actualTrade = Math.min(Math.max(tradeSize, 0), remainingShares);
      remainingShares -= actualTrade;

      timePoints.push(t);
      tradeSizes.push(actualTrade);
      participationRates.push(actualTrade / (dailyVolume / numPeriods));
    }

    // Handle any rounding errors
    if (remainingShares > 1e-10 && tradeSizes.length > 0) {
      const lastIdx = tradeSizes.length - 1;
      tradeSizes[lastIdx] = (tradeSizes[lastIdx] ?? 0) + remainingShares;
    }

    // Expected cost calculation
    const expectedCost = this.computeExpectedCost(tradeSizes, tau);
    const expectedShortfall = this.computeExpectedShortfall(
      tradeSizes,
      tau,
      volatility,
    );

    return {
      timePoints,
      tradeSizes,
      participationRates,
      expectedCost,
      expectedShortfall,
    };
  }

  /** Compute expected cost for a given trajectory */
  computeExpectedCost(tradeSizes: number[], tau: number): number {
    const { permanentImpact, temporaryImpact, initialHoldings, dailyVolume } =
      this.params;
    let cost = 0;
    let remainingShares = initialHoldings;

    for (const tradeSize of tradeSizes) {
      const participationRate = tradeSize / (dailyVolume * tau);
      // Permanent impact cost
      cost += permanentImpact * tradeSize * remainingShares;
      // Temporary impact cost
      cost += temporaryImpact * tradeSize * tradeSize * participationRate;
      remainingShares -= tradeSize;
    }

    return cost;
  }

  /** Compute expected shortfall (risk) */
  computeExpectedShortfall(
    tradeSizes: number[],
    tau: number,
    volatility: number,
  ): number {
    const { riskAversion, initialHoldings } = this.params;
    let variance = 0;
    let remainingShares = initialHoldings;

    for (const tradeSize of tradeSizes) {
      const positionVariance =
        remainingShares * remainingShares * volatility * volatility * tau;
      variance += positionVariance;
      remainingShares -= tradeSize;
    }

    return 0.5 * riskAversion * variance;
  }

  /** Calculate market impact for a single trade */
  calculateMarketImpact(
    quantity: number,
    price: number,
    dailyVolume: number,
    volatility: number,
    participationRate: number,
  ): number {
    const { permanentImpact, temporaryImpact } = this.params;

    // Permanent impact: linear in quantity
    const permImpact = permanentImpact * quantity;

    // Temporary impact: square-root in participation rate
    const tempImpact =
      temporaryImpact * volatility * Math.sqrt(participationRate);

    return (permImpact + tempImpact) * price;
  }

  /** Get parameters */
  getParams(): AlmgrenChrissParams {
    return { ...this.params };
  }

  /** Update parameters */
  updateParams(params: Partial<AlmgrenChrissParams>): void {
    this.params = { ...this.params, ...params };
  }
}

/**
 * Square-Root Market Impact Model
 * Based on: "Market Impact and the Square-Root Law" (Bershova & Rakhlin, 2013)
 */
export class SquareRootModel {
  private params: SquareRootParams;

  constructor(params: SquareRootParams) {
    this.params = params;
  }

  /** Calculate market impact cost */
  calculateImpact(
    quantity: number,
    price: number,
    dailyVolume: number,
    volatility: number,
    spreadBps: number = 0,
  ): { impact: number; spreadCost: number; totalCost: number } {
    const {
      alpha,
      beta,
      dailyVolume: modelDailyVolume,
      volatility: modelVolatility,
      spreadCostBps,
    } = this.params;

    const effectiveDailyVolume = dailyVolume ?? modelDailyVolume;
    const effectiveVolatility = volatility ?? modelVolatility;
    const effectiveSpread = spreadBps ?? spreadCostBps;

    // Participation rate
    const participationRate = quantity / effectiveDailyVolume;

    // Square-root impact model
    // Impact = alpha * volatility * sqrt(participation_rate) * price
    const impact =
      alpha * effectiveVolatility * Math.sqrt(participationRate) * price;

    // Spread cost
    const spreadCost = (effectiveSpread / 10000) * price * quantity;

    // Total cost
    const totalCost = impact * quantity + spreadCost;

    return { impact, spreadCost, totalCost };
  }

  /** Calculate impact for a schedule of trades */
  calculateScheduleImpact(
    trades: { quantity: number; price: number; time: number }[],
    dailyVolume: number,
    volatility: number,
  ): { totalImpact: number; totalSpreadCost: number; impacts: number[] } {
    let totalImpact = 0;
    let totalSpreadCost = 0;
    const impacts: number[] = [];

    for (const trade of trades) {
      const result = this.calculateImpact(
        trade.quantity,
        trade.price,
        dailyVolume,
        volatility,
      );
      totalImpact += result.impact * trade.quantity;
      totalSpreadCost += result.spreadCost;
      impacts.push(result.impact);
    }

    return { totalImpact, totalSpreadCost, impacts };
  }

  /** Get parameters */
  getParams(): SquareRootParams {
    return { ...this.params };
  }

  /** Update parameters */
  updateParams(params: Partial<SquareRootParams>): void {
    this.params = { ...this.params, ...params };
  }
}

/**
 * Transient Impact Model
 * Models impact that decays over time (Obizhaeva & Wang, 2013)
 */
export class TransientImpactModel {
  private params: TransientImpactParams;

  constructor(params: TransientImpactParams) {
    this.params = params;
  }

  /** Calculate transient impact for a sequence of trades */
  calculateTransientImpact(
    trades: { quantity: number; price: number; time: number }[],
    currentTime: number,
  ): number {
    const {
      permanentImpact,
      decayTime,
      initialImpact,
      dailyVolume,
      volatility,
    } = this.params;

    let totalImpact = 0;

    for (const trade of trades) {
      const timeSinceTrade = currentTime - trade.time;
      const decayFactor = Math.exp(-timeSinceTrade / decayTime);

      // Transient impact decays exponentially
      const participationRate = trade.quantity / dailyVolume;
      const tradeImpact =
        initialImpact * volatility * Math.sqrt(participationRate) * decayFactor;
      totalImpact += tradeImpact * trade.quantity * trade.price;
    }

    // Add permanent impact from all trades
    const totalQuantity = trades.reduce((sum, t) => sum + t.quantity, 0);
    const avgPrice =
      trades.reduce((sum, t) => sum + t.price * t.quantity, 0) / totalQuantity;
    const permImpact = permanentImpact * totalQuantity * avgPrice;

    return totalImpact + permImpact;
  }

  /** Calculate impact of a new trade given history */
  calculateNewTradeImpact(
    quantity: number,
    price: number,
    dailyVolume: number,
    volatility: number,
    tradeHistory: { quantity: number; price: number; time: number }[],
    currentTime: number,
  ): number {
    const { permanentImpact, decayTime, initialImpact } = this.params;

    // Impact from decay of previous trades
    let decayedImpact = 0;
    for (const trade of tradeHistory) {
      const timeSinceTrade = currentTime - trade.time;
      const decayFactor = Math.exp(-timeSinceTrade / decayTime);
      const participationRate = trade.quantity / dailyVolume;
      decayedImpact +=
        initialImpact *
        volatility *
        Math.sqrt(participationRate) *
        decayFactor *
        trade.quantity *
        trade.price;
    }

    // Impact of new trade
    const participationRate = quantity / dailyVolume;
    const newTradeImpact =
      initialImpact *
      volatility *
      Math.sqrt(participationRate) *
      quantity *
      price;

    // Permanent impact
    const permImpact = permanentImpact * quantity * price;

    return decayedImpact + newTradeImpact + permImpact;
  }

  /** Get optimal execution schedule (simplified) */
  getOptimalSchedule(
    totalQuantity: number,
    timeHorizon: number,
    numPeriods: number,
    dailyVolume: number,
    volatility: number,
  ): { times: number[]; quantities: number[] } {
    const times: number[] = [];
    const quantities: number[] = [];

    // For transient impact, optimal is often front-loaded but not as aggressive as AC
    // Simplified: exponential decay schedule
    const lambda = Math.log(2) / (timeHorizon / 3); // Half-life at 1/3 horizon

    for (let i = 0; i < numPeriods; i++) {
      const t = (i / numPeriods) * timeHorizon;
      const weight = Math.exp(-lambda * t);
      times.push(t);
      quantities.push(weight);
    }

    // Normalize to total quantity
    const sumWeights = quantities.reduce((a, b) => a + b, 0);
    for (let i = 0; i < quantities.length; i++) {
      quantities[i] = ((quantities[i] ?? 0) / sumWeights) * totalQuantity;
    }

    return { times, quantities };
  }

  /** Get parameters */
  getParams(): TransientImpactParams {
    return { ...this.params };
  }

  /** Update parameters */
  updateParams(params: Partial<TransientImpactParams>): void {
    this.params = { ...this.params, ...params };
  }
}

/**
 * Composite Transaction Cost Model
 * Combines multiple cost models for comprehensive cost estimation
 */
export class CompositeTransactionCostModel {
  private costCalculator: TransactionCostCalculator;
  private almgrenChriss: AlmgrenChrissModel | null = null;
  private squareRoot: SquareRootModel | null = null;
  private transient: TransientImpactModel | null = null;
  private activeModel:
    "almgren-chriss" | "square-root" | "transient" | "composite" = "composite";

  constructor(
    costParams: Partial<CostModelParams> = {},
    almgrenChrissParams?: AlmgrenChrissParams,
    squareRootParams?: SquareRootParams,
    transientParams?: TransientImpactParams,
  ) {
    this.costCalculator = new TransactionCostCalculator(costParams);

    if (almgrenChrissParams) {
      this.almgrenChriss = new AlmgrenChrissModel(almgrenChrissParams);
    }
    if (squareRootParams) {
      this.squareRoot = new SquareRootModel(squareRootParams);
    }
    if (transientParams) {
      this.transient = new TransientImpactModel(transientParams);
    }
  }

  /** Set active impact model */
  setActiveModel(
    model: "almgren-chriss" | "square-root" | "transient" | "composite",
  ): void {
    this.activeModel = model;
  }

  /** Calculate total transaction cost for a fill */
  calculateFillCost(
    fill: Fill,
    order: Order,
    snapshot: MarketSnapshot,
    tradeHistory: { quantity: number; price: number; time: number }[] = [],
  ): CostBreakdown {
    const baseCosts = this.costCalculator.calculateBaseCosts(fill, order);

    // Calculate market impact based on active model
    let marketImpact = 0;
    let spreadCost = 0;

    const dailyVolume = 1000000; // Would come from market data
    const volatility = 0.02; // Would come from market data
    const participationRate = fill.quantity / dailyVolume;

    switch (this.activeModel) {
      case "almgren-chriss":
        if (this.almgrenChriss) {
          marketImpact = this.almgrenChriss.calculateMarketImpact(
            fill.quantity,
            fill.price,
            dailyVolume,
            volatility,
            participationRate,
          );
        }
        break;

      case "square-root":
        if (this.squareRoot) {
          const result = this.squareRoot.calculateImpact(
            fill.quantity,
            fill.price,
            dailyVolume,
            volatility,
            this.getSpreadBps(snapshot),
          );
          marketImpact = result.impact * fill.quantity;
          spreadCost = result.spreadCost;
        }
        break;

      case "transient":
        if (this.transient) {
          marketImpact = this.transient.calculateNewTradeImpact(
            fill.quantity,
            fill.price,
            dailyVolume,
            volatility,
            tradeHistory,
            fill.timestamp.getTime() / 1000,
          );
        }
        break;

      case "composite":
        // Average of all available models
        const impacts: number[] = [];
        let totalSpread = 0;
        let modelCount = 0;

        if (this.almgrenChriss) {
          impacts.push(
            this.almgrenChriss.calculateMarketImpact(
              fill.quantity,
              fill.price,
              dailyVolume,
              volatility,
              participationRate,
            ),
          );
          modelCount++;
        }
        if (this.squareRoot) {
          const result = this.squareRoot.calculateImpact(
            fill.quantity,
            fill.price,
            dailyVolume,
            volatility,
            this.getSpreadBps(snapshot),
          );
          impacts.push(result.impact * fill.quantity);
          totalSpread += result.spreadCost;
          modelCount++;
        }
        if (this.transient) {
          impacts.push(
            this.transient.calculateNewTradeImpact(
              fill.quantity,
              fill.price,
              dailyVolume,
              volatility,
              tradeHistory,
              fill.timestamp.getTime() / 1000,
            ),
          );
          modelCount++;
        }

        if (modelCount > 0) {
          marketImpact = impacts.reduce((a, b) => a + b, 0) / modelCount;
          spreadCost = totalSpread / modelCount;
        }
        break;
    }

    return this.costCalculator.calculateCostBreakdown(
      fill,
      order,
      marketImpact / (fill.quantity * fill.price),
      spreadCost,
    );
  }

  /** Calculate cost for an entire order execution */
  calculateOrderCost(
    order: Order,
    fills: Fill[],
    snapshots: Map<string, MarketSnapshot>,
    tradeHistory: { quantity: number; price: number; time: number }[] = [],
  ): { totalCost: number; totalCostBps: number; breakdown: CostBreakdown[] } {
    const breakdown: CostBreakdown[] = [];
    let totalCost = 0;

    for (const fill of fills) {
      const snapshot = snapshots.get(fill.symbol);
      if (snapshot) {
        const cost = this.calculateFillCost(
          fill,
          order,
          snapshot,
          tradeHistory,
        );
        breakdown.push(cost);
        totalCost += cost.totalCost;
        tradeHistory.push({
          quantity: fill.quantity,
          price: fill.price,
          time: fill.timestamp.getTime() / 1000,
        });
      }
    }

    const totalNotional = fills.reduce(
      (sum, f) => sum + f.price * f.quantity,
      0,
    );
    const totalCostBps =
      totalNotional > 0 ? (totalCost / totalNotional) * 10000 : 0;

    return { totalCost, totalCostBps, breakdown };
  }

  /** Get spread in basis points from snapshot */
  private getSpreadBps(snapshot: MarketSnapshot): number {
    if (snapshot.bid && snapshot.ask && snapshot.ask > snapshot.bid) {
      return (
        ((snapshot.ask - snapshot.bid) / ((snapshot.ask + snapshot.bid) / 2)) *
        10000
      );
    }
    return 10; // Default 10 bps
  }

  /** Get Almgren-Chriss model */
  getAlmgrenChriss(): AlmgrenChrissModel | null {
    return this.almgrenChriss;
  }

  /** Get Square-Root model */
  getSquareRoot(): SquareRootModel | null {
    return this.squareRoot;
  }

  /** Get Transient Impact model */
  getTransient(): TransientImpactModel | null {
    return this.transient;
  }

  /** Get cost calculator */
  getCostCalculator(): TransactionCostCalculator {
    return this.costCalculator;
  }
}

/**
 * Factory for creating standard transaction cost models
 */
export class TransactionCostModelFactory {
  /** Create default composite model */
  static createDefault(): CompositeTransactionCostModel {
    return new CompositeTransactionCostModel(
      DEFAULT_COST_PARAMS,
      {
        permanentImpact: 0.0001,
        temporaryImpact: 0.001,
        riskAversion: 1e-6,
        timeHorizon: 1,
        numPeriods: 390, // 1-min periods in trading day
        initialHoldings: 10000,
        volatility: 0.02,
        dailyVolume: 1000000,
      },
      {
        alpha: 0.1,
        beta: 0.5,
        dailyVolume: 1000000,
        volatility: 0.02,
        spreadCostBps: 10,
      },
      {
        permanentImpact: 0.00005,
        decayTime: 300, // 5 minutes
        initialImpact: 0.1,
        dailyVolume: 1000000,
        volatility: 0.02,
      },
    );
  }

  /** Create model for specific asset class */
  static createForAssetClass(
    assetClass: "equity" | "futures" | "fx" | "crypto",
    avgDailyVolume: number,
    volatility: number,
  ): CompositeTransactionCostModel {
    const baseParams = {
      commissionPerShare: assetClass === "equity" ? 0.005 : 0.001,
      commissionPerTrade: assetClass === "futures" ? 2.0 : 0.0,
      minCommission: assetClass === "equity" ? 1.0 : 0.5,
      exchangeFeesPerShare: assetClass === "equity" ? 0.0002 : 0.0001,
      secFeeRate: assetClass === "equity" ? 0.0000278 : 0,
      finraFeePerShare: assetClass === "equity" ? 0.000145 : 0,
    };

    return new CompositeTransactionCostModel(
      baseParams,
      {
        permanentImpact: 0.0001 * (assetClass === "crypto" ? 10 : 1),
        temporaryImpact: 0.001 * (assetClass === "crypto" ? 5 : 1),
        riskAversion: 1e-6,
        timeHorizon: 1,
        numPeriods: assetClass === "crypto" ? 1440 : 390,
        initialHoldings: 10000,
        volatility,
        dailyVolume: avgDailyVolume,
      },
      {
        alpha: 0.1 * (assetClass === "crypto" ? 2 : 1),
        beta: 0.5,
        dailyVolume: avgDailyVolume,
        volatility,
        spreadCostBps: assetClass === "crypto" ? 50 : 10,
      },
      {
        permanentImpact: 0.00005 * (assetClass === "crypto" ? 10 : 1),
        decayTime: assetClass === "crypto" ? 60 : 300,
        initialImpact: 0.1 * (assetClass === "crypto" ? 2 : 1),
        dailyVolume: avgDailyVolume,
        volatility,
      },
    );
  }
}
