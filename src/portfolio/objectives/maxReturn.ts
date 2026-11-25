/**
 * Maximum Return Objective Implementation
 * Objective: Maximize portfolio expected return w'μ
 * Optionally with risk constraint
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
  returnGradient,
  portfolioVariance,
  varianceGradient,
} from '../objectives';

/**
 * Create maximum return objective function
 * Maximizes: w'μ
 * Optionally subject to w'Σw ≤ targetRisk²
 */
export function createMaxReturnObjective(config: ObjectiveConfig): ObjectiveFunction {
  const targetRisk = config.targetRisk;

  if (targetRisk !== undefined) {
    return createMaxReturnRiskConstrainedObjective(targetRisk);
  }

  return {
    id: 'max-return',
    name: 'Maximum Return',
    type: 'max-return',
    config,
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      return portfolioReturn(weights, expectedReturns);
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      return returnGradient(expectedReturns);
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      return new Float64Array(n * n); // Zero hessian for linear objective
    },

    isConvex(): boolean {
      // Linear objective is both convex and concave
      return true;
    },
  };
}

/**
 * Create maximum return objective with risk constraint
 * Maximizes: w'μ subject to w'Σw ≤ targetRisk²
 */
function createMaxReturnRiskConstrainedObjective(targetRisk: number): ObjectiveFunction {
  const targetVariance = targetRisk * targetRisk;

  return {
    id: 'max-return-risk-constrained',
    name: `Maximum Return (Max Risk: ${targetRisk})`,
    type: 'max-return',
    config: { type: 'max-return', targetRisk },
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const ret = portfolioReturn(weights, expectedReturns);
      const var_ = portfolioVariance(weights, covariance);

      // Quadratic penalty for risk constraint violation
      const penalty = 1e6 * Math.max(0, var_ - targetVariance) ** 2;

      return ret - penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = returnGradient(expectedReturns);

      const var_ = portfolioVariance(weights, covariance);

      if (var_ > targetVariance) {
        const penalty_grad = 2e6 * (var_ - targetVariance);
        const varGrad = varianceGradient(weights, covariance);
        for (let i = 0; i < n; i++) {
          grad[i] -= penalty_grad * varGrad[i];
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
      const hess = new Float64Array(n * n);

      const var_ = portfolioVariance(weights, covariance);

      if (var_ > targetVariance) {
        const penalty_coeff = 2e6;
        const varGrad = varianceGradient(weights, covariance);
        const varHess = new Float64Array(n * n);
        for (let i = 0; i < n * n; i++) {
          varHess[i] = 2 * covariance[i];
        }

        // Hessian of penalty: penalty_coeff * (2 * varGrad * varGrad' + (var_ - targetVar) * varHess)
        for (let i = 0; i < n; i++) {
          for (let j = 0; j < n; j++) {
            hess[i * n + j] = -penalty_coeff * (
              2 * varGrad[i] * varGrad[j] + (var_ - targetVariance) * varHess[i * n + j]
            );
          }
        }
      }

      return hess;
    },

    isConvex(): boolean {
      return false; // Not convex due to penalty term
    },
  };
}

/**
 * Create maximum return objective with drawdown constraint (CVaR-based)
 * Maximizes: w'μ subject to CVaR_α ≤ maxCVaR
 */
export function createMaxReturnCVaRConstrainedObjective(
  maxCVaR: number,
  confidenceLevel: number = 0.95
): ObjectiveFunction {
  const alpha = 1 - confidenceLevel;

  return {
    id: 'max-return-cvar-constrained',
    name: `Maximum Return (Max CVaR: ${maxCVaR} @ ${Math.round(confidenceLevel * 100)}%)`,
    type: 'max-return',
    config: { type: 'max-return', customParams: { maxCVaR, confidenceLevel } },
    direction: 'maximize' as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): number {
      const ret = portfolioReturn(weights, expectedReturns);

      // Analytical CVaR under normality
      const n = weights.length;
      let mu_p = ret;
      let var_p = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        var_p += weights[i] * sum;
      }
      const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);
      const cvar = -mu_p + sigma_p * phi_z / alpha;

      const penalty = 1e6 * Math.max(0, cvar - maxCVaR) ** 2;

      return ret - penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix
    ): Float64Array {
      const n = weights.length;
      const grad = returnGradient(expectedReturns);

      // Portfolio stats
      let mu_p = 0;
      for (let i = 0; i < n; i++) {
        mu_p += weights[i] * expectedReturns[i];
      }

      let var_p = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j] * weights[j];
        }
        var_p += weights[i] * sum;
      }
      const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);
      const cvar = -mu_p + sigma_p * phi_z / alpha;

      if (cvar > maxCVaR) {
        const penalty_coeff = 2e6 * (cvar - maxCVaR);

        // Gradient of CVaR
        const cvar_coeff = phi_z / (alpha * sigma_p);
        for (let i = 0; i < n; i++) {
          let sigma_grad = 0;
          for (let j = 0; j < n; j++) {
            sigma_grad += covariance[i * n + j] * weights[j];
          }
          const cvar_grad_i = -expectedReturns[i] + cvar_coeff * sigma_grad;
          grad[i] -= penalty_coeff * cvar_grad_i;
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return false;
    },
  };
}

/**
 * Standard normal PDF
 */
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

/**
 * Inverse standard normal CDF (probit function)
 */
function inverseNormalCDF(p: number): number {
  if (p <= 0) return -Infinity;
  if (p >= 1) return Infinity;

  const a1 = -39.6968302866538;
  const a2 = 220.946098424521;
  const a3 = -275.928510446969;
  const a4 = 138.357751867269;
  const a5 = -30.6647980661472;
  const a6 = 2.50662827745924;

  const b1 = -54.4760987982241;
  const b2 = 161.585836858041;
  const b3 = -155.698979859887;
  const b4 = 66.8013118877197;
  const b5 = -13.2806815528857;

  const c1 = -0.00778489400243029;
  const c2 = -0.322396458041136;
  const c3 = -2.40075827716184;
  const c4 = -2.54973253934373;
  const c5 = 4.37466414146497;
  const c6 = 2.93816398269878;

  const d1 = 0.00778469570904146;
  const d2 = 0.32246712907004;
  const d3 = 2.445134137143;
  const d4 = 3.75440866190742;

  let q = p - 0.5;
  let r: number;

  if (Math.abs(q) <= 0.425) {
    r = q * q;
    return q * (((((a1 * r + a2) * r + a3) * r + a4) * r + a5) * r + a6) /
      (((((b1 * r + b2) * r + b3) * r + b4) * r + b5) * r + 1);
  } else {
    r = q > 0 ? 1 - p : p;
    r = Math.sqrt(-Math.log(r));
    if (r <= 5) {
      r -= 1.6;
      return (((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
        ((((d1 * r + d2) * r + d3) * r + d4) * r + 1);
    } else {
      r -= 5;
      return q > 0
        ? (((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
          ((((d1 * r + d2) * r + d3) * r + d4) * r + 1)
        : -(((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
          ((((d1 * r + d2) * r + d3) * r + d4) * r + 1);
    }
  }
}