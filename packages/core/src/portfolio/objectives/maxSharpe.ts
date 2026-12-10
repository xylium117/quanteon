/**
 * Maximum Sharpe Ratio Objective Implementation
 * Objective: Maximize Sharpe ratio = (w'μ - r_f) / √(w'Σw)
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from '../types';
import {
  portfolioReturn,
  portfolioVolatility,
  varianceGradient,
  returnGradient,
} from '../objectives';

/**
 * Create maximum Sharpe ratio objective function
 * Maximizes: (w'μ - r_f) / √(w'Σw)
 */
export function createMaxSharpeObjective(config: ObjectiveConfig): ObjectiveFunction {
  const riskFreeRate = config.customParams?.riskFreeRate ?? 0;

  return {
    id: 'max-sharpe',
    name: 'Maximum Sharpe Ratio',
    type: 'max-sharpe',
    config,
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const ret = portfolioReturn(weights, expectedReturns);
      const vol = portfolioVolatility(weights, covariance);
      if (vol === 0) return 0;
      return (ret - riskFreeRate) / vol;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      const ret = portfolioReturn(weights, expectedReturns);
      const vol = portfolioVolatility(weights, covariance);
      const varGrad = varianceGradient(weights, covariance);
      const retGrad = returnGradient(expectedReturns);

      if (vol === 0) return grad;

      const excessReturn = ret - riskFreeRate;

      for (let i = 0; i < n; i++) {
        grad[i] = (retGrad[i] * vol - excessReturn * varGrad[i] / (2 * vol)) / (vol * vol);
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const hess = new Float64Array(n * n);

      const ret = portfolioReturn(weights, expectedReturns);
      const vol = portfolioVolatility(weights, covariance);
      const excessReturn = ret - riskFreeRate;

      if (vol === 0) return hess;

      // Compute variance gradient and Hessian
      const varGrad = varianceGradient(weights, covariance);
      const varHess = new Float64Array(n * n);
      for (let i = 0; i < n * n; i++) {
        varHess[i] = 2 * covariance[i];
      }

      // Sharpe ratio Hessian
      // S = (μ'w - r_f) / σ
      // ∇S = (μ * σ - (μ'w - r_f) * ∇σ) / σ²
      // ∇σ = Σw / σ
      // H = [ -μ * (∇σ)' - (∇σ) * μ' ] / σ²
      //     + 2 * (μ'w - r_f) * ∇σ * (∇σ)' / σ³
      //     - (μ'w - r_f) * ∇²σ / σ²
      // where ∇²σ = (Σ - ∇σ * (∇σ)') / σ²

      const sigma_w = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        sigma_w[i] = sum / vol;
      }

      const vol3 = vol * vol * vol;
      const vol4 = vol3 * vol;

      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          let val = 0;

          // - (μ_i * σ_j + μ_j * σ_i) / σ²
          val -= (expectedReturns[i] * sigma_w[j] + expectedReturns[j] * sigma_w[i]) / (vol * vol);

          // + 2 * excessReturn * σ_i * σ_j / σ³
          val += 2 * excessReturn * sigma_w[i] * sigma_w[j] / vol3;

          // - excessReturn * (Σ_ij / σ - σ_i * σ_j / σ²) / σ²
          val -= excessReturn * (covariance[idx] / vol - sigma_w[i] * sigma_w[j] / (vol * vol)) / (vol * vol);

          hess[idx] = val;
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // Sharpe ratio is not convex (quasi-concave)
      return false;
    },
  };
}

/**
 * Create maximum Sharpe ratio objective with analytical solution
 * For unconstrained case: w* = Σ⁻¹(μ - r_f) / (1'Σ⁻¹(μ - r_f))
 * This can be used as a benchmark or warm start
 */
export function createMaxSharpeAnalyticalObjective(config: ObjectiveConfig): ObjectiveFunction {
  const baseObj = createMaxSharpeObjective(config);

  return {
    ...baseObj,
    id: 'max-sharpe-analytical',
    name: 'Maximum Sharpe Ratio (Analytical)',
    evaluate: baseObj.evaluate,
    gradient: baseObj.gradient,
    hessian: baseObj.hessian,
    isConvex: baseObj.isConvex,
  };
}

/**
 * Compute analytical maximum Sharpe portfolio (unconstrained)
 * w* = Σ⁻¹(μ - r_f) / (1'Σ⁻¹(μ - r_f))
 */
export function computeMaxSharpeWeights(
  expectedReturns: ExpectedReturns,
  covariance: CovarianceMatrix,
  riskFreeRate: number = 0,
  numAssets: number
): Float64Array {
  const n = numAssets;

  // Excess returns
  const excessReturns = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    excessReturns[i] = expectedReturns[i] - riskFreeRate;
  }

  // Solve Σw = excessReturns using Cholesky decomposition
  // For simplicity, using a basic linear solver
  const w = solveLinearSystem(covariance, excessReturns, n);

  // Normalize to sum to 1
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += w[i];
  }

  if (sum === 0) {
    // Equal weights fallback
    for (let i = 0; i < n; i++) {
      w[i] = 1 / n;
    }
  } else {
    for (let i = 0; i < n; i++) {
      w[i] /= sum;
    }
  }

  return w;
}

/**
 * Simple Cholesky-based linear solver for Σx = b
 */
function solveLinearSystem(
  A: CovarianceMatrix,
  b: Float64Array,
  n: number
): Float64Array {
  // Copy matrix for Cholesky decomposition
  const L = new Float64Array(n * n);
  for (let i = 0; i < n * n; i++) {
    L[i] = A[i];
  }

  // Cholesky decomposition: A = LL'
  for (let i = 0; i < n; i++) {
    for (let j = 0; j <= i; j++) {
      let sum = 0;
      for (let k = 0; k < j; k++) {
        sum += L[i * n + k] * L[j * n + k];
      }
      if (i === j) {
        L[i * n + i] = Math.sqrt(Math.max(A[i * n + i] - sum, 1e-10));
      } else {
        L[i * n + j] = (A[i * n + j] - sum) / L[j * n + j];
      }
    }
  }

  // Forward substitution: Ly = b
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let k = 0; k < i; k++) {
      sum += L[i * n + k] * y[k];
    }
    y[i] = (b[i] - sum) / L[i * n + i];
  }

  // Backward substitution: L'x = y
  const x = new Float64Array(n);
  for (let i = n - 1; i >= 0; i--) {
    let sum = 0;
    for (let k = i + 1; k < n; k++) {
      sum += L[k * n + i] * x[k];
    }
    x[i] = (y[i] - sum) / L[i * n + i];
  }

  return x;
}