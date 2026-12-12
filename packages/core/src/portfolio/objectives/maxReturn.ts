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
} from "../types";
import {
  portfolioReturn,
  returnGradient,
  portfolioVariance,
  varianceGradient,
} from "../objectives";
import { inverseNormalCDF } from "../../utils/linearAlgebra";

// Standard normal PDF
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

/**
 * Create maximum return objective function
 * Maximizes: w'μ
 * Optionally subject to w'Σw ≤ targetRisk²
 */
export function createMaxReturnObjective(
  config: ObjectiveConfig,
): ObjectiveFunction {
  const targetRisk = config.targetRisk;

  if (targetRisk !== undefined) {
    return createMaxReturnRiskConstrainedObjective(targetRisk);
  }

  return {
    id: "max-return",
    name: "Maximum Return",
    type: "max-return",
    config,
    direction: "maximize" as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): number {
      return portfolioReturn(weights, expectedReturns);
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): Float64Array {
      return returnGradient(expectedReturns);
    },

    hessian(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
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
function createMaxReturnRiskConstrainedObjective(
  targetRisk: number,
): ObjectiveFunction {
  const targetVariance = targetRisk * targetRisk;

  return {
    id: "max-return-risk-constrained",
    name: `Maximum Return (Max Risk: ${targetRisk})`,
    type: "max-return",
    config: { type: "max-return", targetRisk },
    direction: "maximize" as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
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
      covariance: CovarianceMatrix,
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
      covariance: CovarianceMatrix,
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
            hess[i * n + j] =
              -penalty_coeff *
              (2 * varGrad[i] * varGrad[j] +
                (var_ - targetVariance) * varHess[i * n + j]);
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
  confidenceLevel: number = 0.95,
): ObjectiveFunction {
  const alpha = 1 - confidenceLevel;

  return {
    id: "max-return-cvar-constrained",
    name: `Maximum Return (Max CVaR: ${maxCVaR} @ ${Math.round(confidenceLevel * 100)}%)`,
    type: "max-return",
    config: { type: "max-return", customParams: { maxCVaR, confidenceLevel } },
    direction: "maximize" as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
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
      const cvar = -mu_p + (sigma_p * phi_z) / alpha;

      const penalty = 1e6 * Math.max(0, cvar - maxCVaR) ** 2;

      return ret - penalty;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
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
      const cvar = -mu_p + (sigma_p * phi_z) / alpha;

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
