/**
 * Maximum Diversification Objective Implementation
 * Objective: Maximize diversification ratio = (w'σ) / √(w'Σw)
 * where σ is the vector of asset volatilities
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from '../types';

/**
 * Create maximum diversification objective function
 * Maximizes the diversification ratio
 */
export function createMaxDiversificationObjective(config: ObjectiveConfig): ObjectiveFunction {
  return {
    id: 'max-diversification',
    name: 'Maximum Diversification',
    type: 'max-diversification',
    config,
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      return diversificationRatio(weights, covariance);
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return diversificationRatioGradient(weights, covariance);
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return diversificationRatioHessian(weights, covariance);
    },

    isConvex(): boolean {
      // Diversification ratio is not convex (it's quasi-concave)
      return false;
    },
  };
}

/**
 * Compute diversification ratio: (w'σ) / √(w'Σw)
 */
export function diversificationRatio(
  weights: Weights,
  covariance: CovarianceMatrix
): number {
  const n = weights.length;
  const assetVols = new Float64Array(n);

  for (let i = 0; i < n; i++) {
    assetVols[i] = Math.sqrt(Math.max(covariance[i * n + i], 1e-12));
  }

  let weightedAvgVol = 0;
  for (let i = 0; i < n; i++) {
    weightedAvgVol += weights[i] * assetVols[i];
  }

  // Portfolio variance
  let portVar = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += covariance[i * n + j] * weights[j];
    }
    portVar += weights[i] * sum;
  }

  const portVol = Math.sqrt(Math.max(portVar, 1e-12));
  if (portVol === 0) return 0;

  return weightedAvgVol / portVol;
}

/**
 * Compute gradient of diversification ratio
 * DR = (w'σ) / √(w'Σw)
 * ∇DR = [σ * √(w'Σw) - (w'σ) * (Σw) / √(w'Σw)] / (w'Σw)
 *      = [σ * portVar - (w'σ) * (Σw)] / portVar^(3/2)
 */
export function diversificationRatioGradient(
  weights: Weights,
  covariance: CovarianceMatrix
): Float64Array {
  const n = weights.length;
  const grad = new Float64Array(n);

  // Asset volatilities
  const assetVols = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    assetVols[i] = Math.sqrt(Math.max(covariance[i * n + i], 1e-12));
  }

  // Weighted average volatility
  let weightedAvgVol = 0;
  for (let i = 0; i < n; i++) {
    weightedAvgVol += weights[i] * assetVols[i];
  }

  // Portfolio variance and Σw
  const sigma_w = new Float64Array(n);
  let portVar = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += covariance[i * n + j] * weights[j];
    }
    sigma_w[i] = sum;
    portVar += weights[i] * sum;
  }

  const portVol = Math.sqrt(Math.max(portVar, 1e-12));
  const portVar32 = portVar * portVol;

  if (portVar32 === 0) return grad;

  // Gradient: [σ * portVar - (w'σ) * (Σw)] / portVar^(3/2)
  for (let i = 0; i < n; i++) {
    grad[i] = (assetVols[i] * portVar - weightedAvgVol * sigma_w[i]) / portVar32;
  }

  return grad;
}

/**
 * Compute Hessian of diversification ratio
 */
export function diversificationRatioHessian(
  weights: Weights,
  covariance: CovarianceMatrix
): Float64Array {
  const n = weights.length;
  const hess = new Float64Array(n * n);

  // Asset volatilities
  const assetVols = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    assetVols[i] = Math.sqrt(Math.max(covariance[i * n + i], 1e-12));
  }

  // Weighted average volatility
  let weightedAvgVol = 0;
  for (let i = 0; i < n; i++) {
    weightedAvgVol += weights[i] * assetVols[i];
  }

  // Portfolio variance and Σw
  const sigma_w = new Float64Array(n);
  let portVar = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += covariance[i * n + j] * weights[j];
    }
    sigma_w[i] = sum;
    portVar += weights[i] * sum;
  }

  const portVol = Math.sqrt(Math.max(portVar, 1e-12));
  const portVar32 = portVar * portVol;
  const portVar52 = portVar32 * portVar;

  if (portVar52 === 0) return hess;

  // Hessian: ∂²DR/∂w_i∂w_j
  // DR = (w'σ) / √(w'Σw) = num / den
  // ∂DR/∂w_k = (σ_k * den - num * (Σw)_k / den) / den²
  //         = (σ_k * portVar - num * (Σw)_k) / portVar^(3/2)
  //
  // ∂²DR/∂w_i∂w_j = [δ_ij * den - σ_i * (Σw)_j / den - σ_j * (Σw)_i / den
  //                   + 3/2 * num * (Σw)_i * (Σw)_j / den² - num * Σ_ij / den] / den²
  //
  // After simplification:
  // H_ij = [ -σ_i * (Σw)_j - σ_j * (Σw)_i ] / portVar^(3/2)
  //        + 3 * num * (Σw)_i * (Σw)_j / portVar^(5/2)
  //        - num * Σ_ij / portVar^(3/2)
  //        (diagonal terms have additional δ_ij * portVar / portVar^(3/2) = δ_ij / portVol)

  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      const idx = i * n + j;
      let val = 0;

      // - (σ_i * (Σw)_j + σ_j * (Σw)_i) / portVar^(3/2)
      val -= (assetVols[i] * sigma_w[j] + assetVols[j] * sigma_w[i]) / portVar32;

      // + 3 * num * (Σw)_i * (Σw)_j / portVar^(5/2)
      val += 3 * weightedAvgVol * sigma_w[i] * sigma_w[j] / portVar52;

      // - num * Σ_ij / portVar^(3/2)
      val -= weightedAvgVol * covariance[idx] / portVar32;

      // Diagonal correction: + δ_ij / portVol
      if (i === j) {
        val += 1 / portVol;
      }

      hess[idx] = val;
    }
  }

  return hess;
}

/**
 * Create maximum diversification objective with long-only constraint
 * This is the standard formulation from Choueifaty & Coignard (2008)
 */
export function createMaxDiversificationLongOnlyObjective(config: ObjectiveConfig): ObjectiveFunction {
  const baseObj = createMaxDiversificationObjective(config);

  return {
    ...baseObj,
    id: 'max-diversification-long-only',
    name: 'Maximum Diversification (Long-Only)',
    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      // Penalize negative weights heavily
      let penalty = 0;
      for (let i = 0; i < weights.length; i++) {
        if (weights[i] < 0) {
          penalty += 1e6 * weights[i] * weights[i];
        }
      }
      return baseObj.evaluate(weights, expectedReturns, covariance) - penalty;
    },
    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = baseObj.gradient(weights, expectedReturns, covariance);

      // Add penalty gradient
      for (let i = 0; i < n; i++) {
        if (weights[i] < 0) {
          grad[i] -= 2e6 * weights[i];
        }
      }

      return grad;
    },
  };
}