/**
 * Mean-Variance Objective Implementation
 * Objective: maximize w'μ - λ/2 * w'Σw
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
  portfolioVariance,
  varianceGradient,
  returnGradient,
  varianceHessian,
} from '../objectives';

/**
 * Create mean-variance objective function
 * Maximizes: w'μ - (λ/2) * w'Σw
 * where λ is the risk aversion parameter
 */
export function createMeanVarianceObjective(config: ObjectiveConfig): ObjectiveFunction {
  const riskAversion = config.riskAversion ?? 1.0;

  return {
    id: 'mean-variance',
    name: 'Mean-Variance',
    type: 'mean-variance',
    config,
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const ret = portfolioReturn(weights, expectedReturns);
      const var_ = portfolioVariance(weights, covariance);
      return ret - 0.5 * riskAversion * var_;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const retGrad = returnGradient(expectedReturns);
      const varGrad = varianceGradient(weights, covariance);

      const grad = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        grad[i] = retGrad[i] - 0.5 * riskAversion * varGrad[i];
      }
      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const varHess = varianceHessian(covariance);
      const n = weights.length;
      const hess = new Float64Array(n * n);

      for (let i = 0; i < n * n; i++) {
        hess[i] = -0.5 * riskAversion * varHess[i];
      }
      return hess;
    },

    isConvex(): boolean {
      // Mean-variance is concave (maximizing concave = minimizing convex)
      // The negative of the objective is convex when riskAversion > 0
      return riskAversion > 0;
    },
  };
}

/**
 * Create mean-variance objective with target return constraint
 * Minimizes: w'Σw subject to w'μ = targetReturn
 */
export function createMinVarianceTargetReturnObjective(
  targetReturn: number,
  riskAversion: number = 1.0
): ObjectiveFunction {
  return {
    id: 'min-variance-target-return',
    name: 'Minimum Variance with Target Return',
    type: 'min-variance',
    config: { type: 'min-variance', targetReturn, riskAversion },
    direction: 'minimize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const ret = portfolioReturn(weights, expectedReturns);
      const var_ = portfolioVariance(weights, covariance);
      // Penalty for not meeting target return
      const penalty = Math.max(0, targetReturn - ret) * 1e6;
      return var_ + penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const ret = portfolioReturn(weights, expectedReturns);
      const retGrad = returnGradient(expectedReturns);
      const varGrad = varianceGradient(weights, covariance);

      const grad = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        grad[i] = varGrad[i];
        if (ret < targetReturn) {
          grad[i] -= 1e6 * retGrad[i];
        }
      }
      return grad;
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return varianceHessian(covariance);
    },

    isConvex(): boolean {
      return true; // Variance is convex
    },
  };
}