/**
 * Portfolio Objective Functions
 * Implementation of standard portfolio optimization objectives
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  ObjectiveType,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from "./types";

import { createMeanVarianceObjective } from "./objectives/meanVariance";
import { createCVaRObjective } from "./objectives/cvar";
import { createRiskParityObjective } from "./objectives/riskParity";
import { createMaxDiversificationObjective } from "./objectives/maxDiversification";
import { createEntropyObjective } from "./objectives/entropy";
import { createMaxSharpeObjective } from "./objectives/maxSharpe";
import { createMinVarianceObjective } from "./objectives/minVariance";
import { createMaxReturnObjective } from "./objectives/maxReturn";

/**
 * Factory function to create objective functions by type
 */
export function createObjective(config: ObjectiveConfig): ObjectiveFunction {
  switch (config.type) {
    case "mean-variance":
      return createMeanVarianceObjective(config);
    case "cvar":
      return createCVaRObjective(config);
    case "risk-parity":
      return createRiskParityObjective(config);
    case "max-diversification":
      return createMaxDiversificationObjective(config);
    case "entropy":
      return createEntropyObjective(config);
    case "max-sharpe":
      return createMaxSharpeObjective(config);
    case "min-variance":
      return createMinVarianceObjective(config);
    case "max-return":
      return createMaxReturnObjective(config);
    case "custom":
      throw new Error(
        "Custom objectives must be created directly with createCustomObjective",
      );
    default:
      throw new Error(
        `Unknown objective type: ${(config as ObjectiveConfig).type}`,
      );
  }
}

/**
 * Create a custom objective function
 */
export function createCustomObjective(
  id: string,
  name: string,
  evaluate: ObjectiveFunction["evaluate"],
  gradient: ObjectiveFunction["gradient"],
  hessian: ObjectiveFunction["hessian"] | undefined,
  direction: "maximize" | "minimize",
  config: Partial<ObjectiveConfig> = {},
): ObjectiveFunction {
  return {
    id,
    name,
    type: "custom",
    config: { type: "custom", ...config },
    evaluate,
    gradient,
    hessian,
    isConvex: () => false, // Unknown for custom objectives
    direction,
  };
}

/**
 * Mean-Variance Objective: w'μ - λ/2 * w'Σw
 */
export { createMeanVarianceObjective };

/**
 * CVaR Objective: Minimize Conditional Value at Risk
 */
export { createCVaRObjective };

/**
 * Risk Parity Objective: Equalize risk contributions
 */
export { createRiskParityObjective };

/**
 * Maximum Diversification Objective: Maximize diversification ratio
 */
export { createMaxDiversificationObjective };

/**
 * Entropy Regularization Objective: Maximize entropy of weights
 */
export { createEntropyObjective };

/**
 * Maximum Sharpe Ratio Objective
 */
export { createMaxSharpeObjective };

/**
 * Minimum Variance Objective
 */
export { createMinVarianceObjective };

/**
 * Maximum Return Objective
 */
export { createMaxReturnObjective };

// ============================================================================
// Utility functions for objective evaluation
// ============================================================================

import { simdCovMatVecMul, simdQuadraticForm, simdDot } from "../simd";

/**
 * Compute portfolio variance: w'Σw - SIMD optimized
 */
export function portfolioVariance(
  weights: Weights,
  covariance: CovarianceMatrix,
): number {
  const n = weights.length;
  // Use SIMD-accelerated quadratic form
  return simdQuadraticForm(
    new Float64Array(weights),
    new Float64Array(covariance),
    n
  );
}

/**
 * Compute portfolio expected return: w'μ - SIMD optimized
 */
export function portfolioReturn(
  weights: Weights,
  expectedReturns: ExpectedReturns,
): number {
  return simdDot(new Float64Array(weights), new Float64Array(expectedReturns));
}

/**
 * Compute portfolio volatility: sqrt(w'Σw)
 */
export function portfolioVolatility(
  weights: Weights,
  covariance: CovarianceMatrix,
): number {
  return Math.sqrt(portfolioVariance(weights, covariance));
}

/**
 * Compute gradient of portfolio variance: 2 * Σw - SIMD optimized
 */
export function varianceGradient(
  weights: Weights,
  covariance: CovarianceMatrix,
): Float64Array {
  const n = weights.length;
  // Use SIMD-accelerated covariance matrix-vector multiply
  const result = simdCovMatVecMul(
    new Float64Array(covariance),
    new Float64Array(weights),
    n
  );
  // Scale by 2
  for (let i = 0; i < n; i++) {
    result[i] = 2 * result[i];
  }
  return result;
}

/**
 * Compute gradient of portfolio return: μ
 */
export function returnGradient(expectedReturns: ExpectedReturns): Float64Array {
  return new Float64Array(expectedReturns);
}

/**
 * Compute Hessian of portfolio variance: 2 * Σ
 */
export function varianceHessian(covariance: CovarianceMatrix): Float64Array {
  const hess = new Float64Array(covariance.length);
  for (let i = 0; i < covariance.length; i++) {
    hess[i] = 2 * covariance[i]!;
  }
  return hess;
}

/**
 * Compute Sharpe ratio
 */
export function sharpeRatio(
  weights: Weights,
  expectedReturns: ExpectedReturns,
  covariance: CovarianceMatrix,
  riskFreeRate: number = 0,
): number {
  const ret = portfolioReturn(weights, expectedReturns);
  const vol = portfolioVolatility(weights, covariance);
  if (vol === 0) return 0;
  return (ret - riskFreeRate) / vol;
}

/**
 * Compute gradient of Sharpe ratio
 */
export function sharpeRatioGradient(
  weights: Weights,
  expectedReturns: ExpectedReturns,
  covariance: CovarianceMatrix,
  riskFreeRate: number = 0,
): Float64Array {
  const n = weights.length;
  const ret = portfolioReturn(weights, expectedReturns);
  const vol = portfolioVolatility(weights, covariance);
  const varGrad = varianceGradient(weights, covariance);
  const retGrad = returnGradient(expectedReturns);

  const grad = new Float64Array(n);
  if (vol === 0) return grad;

  const excessReturn = ret - riskFreeRate;
  for (let i = 0; i < n; i++) {
    grad[i] =
      (retGrad[i]! * vol - (excessReturn * varGrad[i]!) / (2 * vol)) /
      (vol * vol);
  }
  return grad;
}

/**
 * Compute diversification ratio: (w'σ) / sqrt(w'Σw)
 * where σ is the vector of asset volatilities
 */
export function diversificationRatio(
  weights: Weights,
  covariance: CovarianceMatrix,
): number {
  const n = weights.length;
  const assetVols = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    assetVols[i] = Math.sqrt(covariance[i * n + i]!);
  }

  let weightedAvgVol = 0;
  for (let i = 0; i < n; i++) {
    weightedAvgVol += weights[i]! * assetVols[i]!;
  }

  const portVol = portfolioVolatility(weights, covariance);
  if (portVol === 0) return 0;
  return weightedAvgVol / portVol;
}

/**
 * Compute risk contributions: w_i * (Σw)_i / (w'Σw)
 */
export function riskContributions(
  weights: Weights,
  covariance: CovarianceMatrix,
): Float64Array {
  const n = weights.length;
  const contributions = new Float64Array(n);
  const portVar = portfolioVariance(weights, covariance);

  if (portVar === 0) return contributions;

  for (let i = 0; i < n; i++) {
    let marginalRisk = 0;
    for (let j = 0; j < n; j++) {
      marginalRisk += covariance[i * n + j]! * weights[j]!;
    }
    contributions[i] = (weights[i]! * marginalRisk) / portVar;
  }
  return contributions;
}

/**
 * Compute entropy of portfolio weights: -Σ w_i log(w_i)
 */
export function portfolioEntropy(weights: Weights): number {
  let entropy = 0;
  for (let i = 0; i < weights.length; i++) {
    const w = weights[i]!;
    if (w > 0) {
      entropy -= w * Math.log(w);
    }
  }
  return entropy;
}

/**
 * Compute gradient of entropy: -log(w) - 1
 */
export function entropyGradient(weights: Weights): Float64Array {
  const n = weights.length;
  const grad = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    const w = weights[i]!;
    grad[i] = w > 0 ? -(Math.log(w) + 1) : 0;
  }
  return grad;
}

/**
 * Compute Hessian of entropy: -diag(1/w)
 */
export function entropyHessian(weights: Weights): Float64Array {
  const n = weights.length;
  const hess = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    const w = weights[i]!;
    hess[i * n + i] = w > 0 ? -1 / w : 0;
  }
  return hess;
}
