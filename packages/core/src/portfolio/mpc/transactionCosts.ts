/**
 * Transaction Cost Models for Portfolio Optimization
 * Implements various transaction cost models: linear, quadratic, Almgren-Chriss, square-root, etc.
 */

import type {
  Weights,
  TransactionCostConfig,
  TransactionCostModelType,
} from "./mpcTypes";
import { asWeights } from "../../utils/linearAlgebra";

/**
 * Compute transaction costs for a weight change
 */
export function computeTransactionCosts(
  prevWeights: Weights,
  newWeights: Weights,
  config: TransactionCostConfig,
  prices?: number[],
  volumes?: number[],
): number {
  const n = prevWeights.length;
  const weightChange = new Float64Array(n);

  for (let i = 0; i < n; i++) {
    weightChange[i] = Math.abs(newWeights[i] - prevWeights[i]);
  }

  const turnover = weightChange.reduce((a, b) => a + b, 0);

  switch (config.type) {
    case "linear":
      return computeLinearCosts(turnover, config);

    case "quadratic":
      return computeQuadraticCosts(weightChange, config);

    case "almgren-chriss":
      return computeAlmgrenChrissCosts(
        weightChange,
        prevWeights,
        newWeights,
        config,
        prices,
        volumes,
      );

    case "square-root":
      return computeSquareRootCosts(weightChange, config, prices, volumes);

    case "piecewise-linear":
      return computePiecewiseLinearCosts(turnover, config);

    case "market-impact":
      return computeMarketImpactCosts(
        weightChange,
        prevWeights,
        newWeights,
        config,
        prices,
        volumes,
      );

    default:
      return computeLinearCosts(turnover, config);
  }
}

/**
 * Linear transaction cost model: cost = linearCostBps * turnover / 10000
 */
function computeLinearCosts(
  turnover: number,
  config: TransactionCostConfig,
): number {
  const linearCostBps = config.linearCostBps ?? 10;
  return (linearCostBps / 10000) * turnover;
}

/**
 * Quadratic transaction cost model: cost = sum(quadraticCost * weightChange^2)
 */
function computeQuadraticCosts(
  weightChange: Float64Array,
  config: TransactionCostConfig,
): number {
  const quadraticCost = config.quadraticCost ?? 0.001;
  let cost = 0;
  for (let i = 0; i < weightChange.length; i++) {
    cost += quadraticCost * weightChange[i] * weightChange[i];
  }
  return cost;
}

/**
 * Almgren-Chriss transaction cost model
 * Permanent impact: γ * (Δx)  (affects all future trades)
 * Temporary impact: η * (Δx)^2  (affects current trade only)
 * Total cost = sum over periods of (γ * Δx + η * (Δx)^2) * price
 */
function computeAlmgrenChrissCosts(
  weightChange: Float64Array,
  prevWeights: Weights,
  newWeights: Weights,
  config: TransactionCostConfig,
  prices?: number[],
  volumes?: number[],
): number {
  const ac = config.almgrenChriss ?? {
    permanentImpact: 0.001,
    temporaryImpact: 0.01,
    riskAversion: 1.0,
    timeHorizon: 10,
  };

  const n = weightChange.length;
  let totalCost = 0;

  for (let i = 0; i < n; i++) {
    const price = prices?.[i] ?? 1.0;
    const delta = weightChange[i];

    // Permanent impact cost (half-spread approximation)
    const permanentCost = ac.permanentImpact * delta * price;

    // Temporary impact cost
    const temporaryCost = ac.temporaryImpact * delta * delta * price;

    totalCost += permanentCost + temporaryCost;
  }

  // Add risk cost (variance of execution)
  if (config.almgrenChriss?.riskAversion) {
    const portfolioVariance = 0; // Would need covariance matrix
    totalCost +=
      0.5 *
      config.almgrenChriss.riskAversion *
      portfolioVariance *
      config.almgrenChriss.timeHorizon;
  }

  return totalCost;
}

/**
 * Square-root market impact model
 * Cost = impactCoeff * sqrt(|Δx| / ADV) * price * |Δx|
 * Based on Kyle's lambda and square-root law
 */
function computeSquareRootCosts(
  weightChange: Float64Array,
  config: TransactionCostConfig,
  prices?: number[],
  volumes?: number[],
): number {
  const sr = config.squareRoot ?? {
    impactCoeff: 0.1,
    dailyVolume: 1e6,
    maxParticipationRate: 0.1,
  };

  const n = weightChange.length;
  let totalCost = 0;

  for (let i = 0; i < n; i++) {
    const price = prices?.[i] ?? 1.0;
    const volume = volumes?.[i] ?? sr.dailyVolume;
    const delta = weightChange[i];
    const absDelta = Math.abs(delta);

    // Participation rate
    const participationRate = absDelta / volume;

    // Cap at max participation rate
    const cappedParticipation = Math.min(
      participationRate,
      sr.maxParticipationRate,
    );

    // Square-root impact cost
    const impactCost =
      sr.impactCoeff * Math.sqrt(cappedParticipation) * price * absDelta;

    totalCost += impactCost;
  }

  return totalCost;
}

/**
 * Piecewise linear transaction cost model
 * Different cost rates for different turnover tiers
 */
function computePiecewiseLinearCosts(
  turnover: number,
  config: TransactionCostConfig,
): number {
  const pw = config.piecewiseLinear ?? {
    breakpoints: [0.1, 0.5, 1.0],
    rates: [10, 15, 20, 30], // bps
  };

  let remainingTurnover = turnover;
  let totalCost = 0;
  let prevBreakpoint = 0;

  for (let i = 0; i < pw.breakpoints.length; i++) {
    const bp = pw.breakpoints[i];
    const rate = pw.rates[i] / 10000; // Convert bps to decimal

    const tierSize = Math.min(remainingTurnover, bp - prevBreakpoint);
    totalCost += tierSize * rate;
    remainingTurnover -= tierSize;
    prevBreakpoint = bp;

    if (remainingTurnover <= 0) break;
  }

  // Remaining turnover at highest rate
  if (remainingTurnover > 0) {
    const highestRate = pw.rates[pw.rates.length - 1] / 10000;
    totalCost += remainingTurnover * highestRate;
  }

  return totalCost;
}

/**
 * Market impact model combining spread cost and price impact
 * Spread cost: 0.5 * spread * |Δx|
 * Price impact: volatility * sqrt(|Δx| / ADV) * |Δx|
 */
function computeMarketImpactCosts(
  weightChange: Float64Array,
  prevWeights: Weights,
  newWeights: Weights,
  config: TransactionCostConfig,
  prices?: number[],
  volumes?: number[],
): number {
  const mi = config.marketImpact ?? {
    volatility: 0.02,
    adv: 1e6,
    spreadBps: 10,
  };

  const n = weightChange.length;
  let totalCost = 0;

  for (let i = 0; i < n; i++) {
    const price = prices?.[i] ?? 1.0;
    const volume = volumes?.[i] ?? mi.adv;
    const delta = weightChange[i];
    const absDelta = Math.abs(delta);

    // Spread cost (half spread)
    const spreadCost = 0.5 * (mi.spreadBps / 10000) * price * absDelta;

    // Price impact (square-root model)
    const participationRate = absDelta / volume;
    const impactCost =
      mi.volatility * Math.sqrt(participationRate) * price * absDelta;

    totalCost += spreadCost + impactCost;
  }

  return totalCost;
}

/**
 * Compute transaction costs for a sequence of weights (multi-period)
 */
export function computeMultiPeriodTransactionCosts(
  weightsTrajectory: Weights[],
  config: TransactionCostConfig,
  prices?: number[][],
  volumes?: number[][],
): number[] {
  const nPeriods = weightsTrajectory.length;
  const costs: number[] = [];

  for (let t = 1; t < nPeriods; t++) {
    const periodPrices = prices?.[t];
    const periodVolumes = volumes?.[t];
    const cost = computeTransactionCosts(
      weightsTrajectory[t - 1],
      weightsTrajectory[t],
      config,
      periodPrices,
      periodVolumes,
    );
    costs.push(cost);
  }

  return costs;
}

/**
 * Estimate transaction cost parameters from historical data
 */
export function estimateTransactionCostParams(
  trades: Array<{
    size: number; // Dollar value
    price: number;
    volume: number; // Daily volume
    spread: number; // Bid-ask spread in bps
    volatility: number;
    executionCost: number; // Actual execution cost in bps
  }>,
): {
  linearCostBps: number;
  squareRootCoeff: number;
  spreadBps: number;
} {
  // Simple regression to estimate parameters
  let sumLinear = 0;
  let sumSqrt = 0;
  let sumSpread = 0;
  let count = 0;

  for (const trade of trades) {
    const participationRate = trade.size / trade.volume;
    const sqrtParticipation = Math.sqrt(participationRate);

    sumLinear += trade.executionCost;
    sumSqrt += trade.executionCost / sqrtParticipation;
    sumSpread += trade.spread;
    count++;
  }

  return {
    linearCostBps: sumLinear / count,
    squareRootCoeff: sumSqrt / count,
    spreadBps: sumSpread / count,
  };
}

/**
 * Create transaction cost config from estimated parameters
 */
export function createTransactionCostConfig(
  type: TransactionCostModelType,
  params: {
    linearCostBps?: number;
    quadraticCost?: number;
    almgrenChriss?: TransactionCostConfig["almgrenChriss"];
    squareRoot?: TransactionCostConfig["squareRoot"];
    piecewiseLinear?: TransactionCostConfig["piecewiseLinear"];
    marketImpact?: TransactionCostConfig["marketImpact"];
  },
): TransactionCostConfig {
  return {
    type,
    ...params,
  };
}

/**
 * Default transaction cost configurations for common scenarios
 */
export const TRANSACTION_COST_PRESETS = {
  /** Low cost: large cap equities, high liquidity */
  low: {
    type: "linear" as TransactionCostModelType,
    linearCostBps: 5,
  },

  /** Medium cost: mid cap equities */
  medium: {
    type: "linear" as TransactionCostModelType,
    linearCostBps: 15,
  },

  /** High cost: small cap / emerging markets */
  high: {
    type: "linear" as TransactionCostModelType,
    linearCostBps: 50,
  },

  /** Almgren-Chriss for large institutional trades */
  institutional: {
    type: "almgren-chriss" as TransactionCostModelType,
    almgrenChriss: {
      permanentImpact: 0.0005,
      temporaryImpact: 0.005,
      riskAversion: 1.0,
      timeHorizon: 20,
    },
  },

  /** Square-root model for market impact aware optimization */
  marketAware: {
    type: "square-root" as TransactionCostModelType,
    squareRoot: {
      impactCoeff: 0.1,
      dailyVolume: 1e6,
      maxParticipationRate: 0.1,
    },
  },

  /** Full market impact model with spread */
  fullImpact: {
    type: "market-impact" as TransactionCostModelType,
    marketImpact: {
      volatility: 0.02,
      adv: 1e6,
      spreadBps: 10,
    },
  },
} as const;
