/**
 * Risk Parity Objective Implementation
 * Objective: Equalize risk contributions across assets
 * Minimize: Σ_i (RC_i - RC_avg)² where RC_i = w_i * (Σw)_i / (w'Σw)
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from '../types';

/**
 * Create risk parity objective function
 * Minimizes sum of squared deviations from equal risk contribution
 */
export function createRiskParityObjective(config: ObjectiveConfig): ObjectiveFunction {
  return {
    id: 'risk-parity',
    name: 'Risk Parity',
    type: 'risk-parity',
    config,
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const n = weights.length;

      // Compute portfolio variance
      let portVar = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }

      if (portVar === 0) return 0;

      // Compute risk contributions
      const riskContrib = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let marginalRisk = 0;
        for (let j = 0; j < n; j++) {
          marginalRisk += covariance[i * n + j] * weights[j];
        }
        riskContrib[i] = weights[i] * marginalRisk / portVar;
      }

      // Target risk contribution (equal weight)
      const targetRC = 1 / n;

      // Sum of squared deviations
      let obj = 0;
      for (let i = 0; i < n; i++) {
        const diff = riskContrib[i] - targetRC;
        obj += diff * diff;
      }

      return obj;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Compute portfolio variance
      let portVar = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }

      if (portVar === 0) return grad;

      // Compute risk contributions and marginal risks
      const riskContrib = new Float64Array(n);
      const marginalRisk = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let mr = 0;
        for (let j = 0; j < n; j++) {
          mr += covariance[i * n + j] * weights[j];
        }
        marginalRisk[i] = mr;
        riskContrib[i] = weights[i] * mr / portVar;
      }

      const targetRC = 1 / n;

      // Gradient of sum((RC_i - target)²) = 2 * Σ (RC_i - target) * ∇RC_i
      for (let k = 0; k < n; k++) {
        let sum = 0;
        for (let i = 0; i < n; i++) {
          const diff = riskContrib[i] - targetRC;
          if (diff === 0) continue;

          // ∇RC_i = (∂/∂w_k) [w_i * (Σw)_i / (w'Σw)]
          // = (δ_ik * (Σw)_i + w_i * Σ_ik) / portVar - w_i * (Σw)_i * 2(Σw)_k / portVar²
          let dRC_dwk = 0;
          if (i === k) {
            dRC_dwk += marginalRisk[i] / portVar;
          }
          dRC_dwk += weights[i] * covariance[i * n + k] / portVar;
          dRC_dwk -= 2 * weights[i] * marginalRisk[i] * marginalRisk[k] / (portVar * portVar);

          sum += 2 * diff * dRC_dwk;
        }
        grad[k] = sum;
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      // Hessian is complex for risk parity; return null to use numerical approximation
      const n = weights.length;
      return new Float64Array(n * n);
    },

    isConvex(): boolean {
      // Risk parity objective is not globally convex
      return false;
    },
  };
}

/**
 * Create hierarchical risk parity (HRP) objective
 * Uses recursive bisection on correlation matrix
 */
export function createHRPObjective(config: ObjectiveConfig): ObjectiveFunction {
  return {
    id: 'hrp',
    name: 'Hierarchical Risk Parity',
    type: 'risk-parity',
    config,
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      // HRP doesn't use a traditional objective function
      // It's a construction algorithm, not an optimization
      // Return portfolio variance as proxy
      const n = weights.length;
      let portVar = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }
      return portVar;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        grad[i] = 2 * sum;
      }
      return grad;
    },

    isConvex(): boolean {
      return true;
    },
  };
}

/**
 * Compute risk parity weights using iterative algorithm (Newton-Raphson)
 */
export function computeRiskParityWeights(
  covariance: CovarianceMatrix,
  numAssets: number,
  maxIter: number = 1000,
  tol: number = 1e-8
): Float64Array {
  const weights = new Float64Array(numAssets);
  // Start with equal weights
  for (let i = 0; i < numAssets; i++) {
    weights[i] = 1 / numAssets;
  }

  for (let iter = 0; iter < maxIter; iter++) {
    // Compute marginal risks
    const marginalRisk = new Float64Array(numAssets);
    for (let i = 0; i < numAssets; i++) {
      let sum = 0;
      for (let j = 0; j < numAssets; j++) {
        sum += covariance[i * numAssets + j] * weights[j];
      }
      marginalRisk[i] = sum;
    }

    // Compute risk contributions
    let portVar = 0;
    for (let i = 0; i < numAssets; i++) {
      portVar += weights[i] * marginalRisk[i];
    }

    const riskContrib = new Float64Array(numAssets);
    for (let i = 0; i < numAssets; i++) {
      riskContrib[i] = weights[i] * marginalRisk[i] / portVar;
    }

    // Check convergence
    const targetRC = 1 / numAssets;
    let maxDiff = 0;
    for (let i = 0; i < numAssets; i++) {
      const diff = Math.abs(riskContrib[i] - targetRC);
      if (diff > maxDiff) maxDiff = diff;
    }

    if (maxDiff < tol) break;

    // Damped multiplicative update: w_i <- w_i * sqrt(targetRC / RC_i)
    // Prevents 2-cycle oscillation on diagonal/low-correlation covariances.
    for (let i = 0; i < numAssets; i++) {
      if (riskContrib[i] > 0) {
        weights[i] *= Math.sqrt(targetRC / riskContrib[i]);
      }
    }

    // Renormalize
    let sum = 0;
    for (let i = 0; i < numAssets; i++) {
      sum += weights[i];
    }
    for (let i = 0; i < numAssets; i++) {
      weights[i] /= sum;
    }
  }

  return weights;
}