/**
 * CVaR (Conditional Value at Risk) Objective Implementation
 * Objective: Minimize CVaR at confidence level α
 * CVaR_α = min_η { η + (1/(1-α)) * E[max(-w'r - η, 0)] }
 */

import type {
  ObjectiveFunction,
  ObjectiveConfig,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from "../types";
import { inverseNormalCDF } from "../../utils/linearAlgebra";

// Standard normal PDF
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

/**
 * Create CVaR objective function using scenario-based approach
 * Minimizes CVaR at given confidence level
 */
export function createCVaRObjective(
  config: ObjectiveConfig,
): ObjectiveFunction {
  const confidenceLevel = config.confidenceLevel ?? 0.95;
  const alpha = 1 - confidenceLevel;

  return {
    id: "cvar",
    name: `CVaR (${Math.round(confidenceLevel * 100)}%)`,
    type: "cvar",
    config,
    direction: "minimize" as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): number {
      // For analytical CVaR under normality assumption:
      // CVaR_α = -μ_p + σ_p * φ(Φ⁻¹(α)) / α
      // where φ is standard normal PDF, Φ⁻¹ is inverse CDF
      const n = weights.length;
      let mu_p = 0;
      for (let i = 0; i < n; i++) {
        mu_p += weights[i]! * expectedReturns[i]!;
      }

      // Portfolio variance
      let var_p = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j]! * weights[j]!;
        }
        var_p += weights[i]! * sum;
      }
      const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

      // Standard normal quantile and PDF at quantile
      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);

      // CVaR = -μ_p + σ_p * φ(z_α) / α
      return -mu_p + (sigma_p * phi_z) / alpha;
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Portfolio mean and variance
      let mu_p = 0;
      for (let i = 0; i < n; i++) {
        mu_p += weights[i]! * expectedReturns[i]!;
      }

      let var_p = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j]! * weights[j]!;
        }
        var_p += weights[i]! * sum;
      }
      const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);
      const cvar_coeff = phi_z / (alpha * sigma_p);

      // Gradient: -μ + cvar_coeff * Σw
      for (let i = 0; i < n; i++) {
        let sigma_grad = 0;
        for (let j = 0; j < n; j++) {
          sigma_grad += covariance[i * n + j]! * weights[j]!;
        }
        grad[i] = -expectedReturns[i]! + cvar_coeff * sigma_grad;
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

      // Portfolio variance
      let var_p = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j]! * weights[j]!;
        }
        var_p += weights[i]! * sum;
      }
      const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);

      // Hessian of CVaR: (φ(z_α)/α) * (Σ/σ_p - (Σw)(Σw)'/σ_p³)
      const coeff = phi_z / alpha;
      const sigma_p_cubed = sigma_p * sigma_p * sigma_p;

      // Compute Σw
      const sigma_w = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += covariance[i * n + j]! * weights[j]!;
        }
        sigma_w[i] = sum;
      }

      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          hess[idx] =
            coeff *
            (covariance[idx]! / sigma_p -
              (sigma_w[i]! * sigma_w[j]!) / sigma_p_cubed);
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // CVaR is convex
      return true;
    },
  };
}

/**
 * Create CVaR objective using historical scenarios (more accurate for non-normal returns)
 */
export function createCVaRScenarioObjective(
  scenarios: Float64Array, // shape: (numScenarios × numAssets)
  numAssets: number,
  confidenceLevel: number = 0.95,
): ObjectiveFunction {
  const numScenarios = scenarios.length / numAssets;
  const alpha = 1 - confidenceLevel;

  return {
    id: "cvar-scenario",
    name: `CVaR Scenario (${Math.round(confidenceLevel * 100)}%)`,
    type: "cvar",
    config: { type: "cvar", confidenceLevel },
    direction: "minimize" as const,

    evaluate(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): number {
      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let s = 0; s < numScenarios; s++) {
        let ret = 0;
        for (let i = 0; i < numAssets; i++) {
          ret += weights[i]! * scenarios[s * numAssets + i]!;
        }
        portfolioReturns[s] = ret;
      }

      // Sort returns
      const sortedReturns = new Float64Array(portfolioReturns);
      sortedReturns.sort((a, b) => a - b);

      // CVaR = average of worst (1-α) scenarios
      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      let cvar = 0;
      for (let i = 0; i < numTail; i++) {
        cvar += sortedReturns[i]!;
      }
      return -cvar / numTail; // Negative because we minimize
    },

    gradient(
      weights: Weights,
      expectedReturns: ExpectedReturns,
      covariance: CovarianceMatrix,
    ): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let s = 0; s < numScenarios; s++) {
        let ret = 0;
        for (let i = 0; i < numAssets; i++) {
          ret += weights[i]! * scenarios[s * numAssets + i]!;
        }
        portfolioReturns[s] = ret;
      }

      // Find indices of worst scenarios
      const indices = Array.from({ length: numScenarios }, (_, i) => i);
      indices.sort((a, b) => portfolioReturns[a]! - portfolioReturns[b]!);

      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      const tailIndices = indices.slice(0, numTail);

      // Gradient = average of scenario returns for tail scenarios
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (const s of tailIndices) {
          sum += scenarios[s * numAssets + i]!;
        }
        grad[i] = -sum / numTail;
      }

      return grad;
    },

    isConvex(): boolean {
      return true;
    },
  };
}
