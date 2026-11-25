/**
 * Minimum Variance Objective Implementation
 * Objective: Minimize portfolio variance w'Σw
 * Optionally with target return constraint
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from '../types';
import {
  portfolioVariance,
  varianceGradient,
  varianceHessian,
} from '../objectives';

/**
 * Create minimum variance objective function
 * Minimizes: w'Σw
 * Optionally subject to w'μ = targetReturn
 */
export function createMinVarianceObjective(config: ObjectiveConfig): ObjectiveFunction {
  const targetReturn = config.targetReturn;

  if (targetReturn !== undefined) {
    return createMinVarianceTargetReturnObjective(targetReturn);
  }

  return {
    id: 'min-variance',
    name: 'Minimum Variance',
    type: 'min-variance',
    config,
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      return portfolioVariance(weights, covariance);
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return varianceGradient(weights, covariance);
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return varianceHessian(covariance);
    },

    isConvex(): boolean {
      // Variance is convex
      return true;
    },
  };
}

/**
 * Create minimum variance objective with target return
 * Minimizes: w'Σw subject to w'μ = targetReturn
 */
function createMinVarianceTargetReturnObjective(targetReturn: number): ObjectiveFunction {
  return {
    id: 'min-variance-target-return',
    name: `Minimum Variance (Target Return: ${targetReturn})`,
    type: 'min-variance',
    config: { type: 'min-variance', targetReturn },
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const n = weights.length;
      let ret = 0;
      for (let i = 0; i < n; i++) {
        ret += weights[i] * expectedReturns[i];
      }

      const var_ = portfolioVariance(weights, covariance);

      // Quadratic penalty for return constraint violation
      const penalty = 1e6 * Math.max(0, targetReturn - ret) ** 2;

      return var_ + penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = varianceGradient(weights, covariance);

      let ret = 0;
      for (let i = 0; i < n; i++) {
        ret += weights[i] * expectedReturns[i];
      }

      if (ret < targetReturn) {
        const penalty_grad = 2e6 * (targetReturn - ret);
        for (let i = 0; i < n; i++) {
          grad[i] -= penalty_grad * expectedReturns[i];
        }
      }

      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const hess = varianceHessian(covariance);

      let ret = 0;
      for (let i = 0; i < n; i++) {
        ret += weights[i] * expectedReturns[i];
      }

      if (ret < targetReturn) {
        // Add penalty hessian: 2e6 * μ * μ'
        for (let i = 0; i < n; i++) {
          for (let j = 0; j < n; j++) {
            hess[i * n + j] += 2e6 * expectedReturns[i] * expectedReturns[j];
          }
        }
      }

      return hess;
    },

    isConvex(): boolean {
      return true;
    },
  };
}

/**
 * Create global minimum variance portfolio (analytical solution)
 * w* = Σ⁻¹1 / (1'Σ⁻¹1)
 */
export function computeGlobalMinVarianceWeights(
  covariance: CovarianceMatrix,
  numAssets: number
): Float64Array {
  const n = numAssets;

  // Vector of ones
  const ones = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    ones[i] = 1;
  }

  // Solve Σw = 1
  const w = solveLinearSystem(covariance, ones, n);

  // Normalize to sum to 1
  let sum = 0;
  for (let i = 0; i < n; i++) {
    sum += w[i];
  }

  if (sum === 0) {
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
 * Create minimum variance objective with risk budget constraints
 * Minimizes variance subject to risk contribution limits
 */
export function createMinVarianceRiskBudgetObjective(
  maxRiskContribution: Float64Array
): ObjectiveFunction {
  return {
    id: 'min-variance-risk-budget',
    name: 'Minimum Variance with Risk Budget',
    type: 'min-variance',
    config: { type: 'min-variance' },
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const n = weights.length;
      const var_ = portfolioVariance(weights, covariance);

      // Add penalty for exceeding risk budgets
      let penalty = 0;
      for (let i = 0; i < n; i++) {
        let marginalRisk = 0;
        for (let j = 0; j < n; j++) {
          marginalRisk += covariance[i * n + j] * weights[j];
        }
        const rc = weights[i] * marginalRisk / var_;
        if (rc > maxRiskContribution[i]) {
          penalty += 1e6 * (rc - maxRiskContribution[i]) ** 2;
        }
      }

      return var_ + penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = varianceGradient(weights, covariance);

      let var_ = portfolioVariance(weights, covariance);
      if (var_ === 0) return grad;

      const marginalRisk = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        marginalRisk[i] = sum;
      }

      for (let i = 0; i < n; i++) {
        const rc = weights[i] * marginalRisk[i] / var_;
        if (rc > maxRiskContribution[i]) {
          const penalty_coeff = 2e6 * (rc - maxRiskContribution[i]);
          // Gradient of risk contribution
          for (let k = 0; k < n; k++) {
            let dRC_dwk = 0;
            if (i === k) {
              dRC_dwk += marginalRisk[i] / var_;
            }
            dRC_dwk += weights[i] * covariance[i * n + k] / var_;
            dRC_dwk -= 2 * weights[i] * marginalRisk[i] * marginalRisk[k] / (var_ * var_);
            grad[k] += penalty_coeff * dRC_dwk;
          }
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return true;
    },
  };
}

/**
 * Simple Cholesky-based linear solver for Σx = b
 */
function solveLinearSystem(
  A: CovarianceMatrix,
  b: Float64Array,
  n: number
): Float64Array {
  const L = new Float64Array(n * n);
  for (let i = 0; i < n * n; i++) {
    L[i] = A[i];
  }

  // Cholesky decomposition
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

  // Forward substitution
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let k = 0; k < i; k++) {
      sum += L[i * n + k] * y[k];
    }
    y[i] = (b[i] - sum) / L[i * n + i];
  }

  // Backward substitution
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