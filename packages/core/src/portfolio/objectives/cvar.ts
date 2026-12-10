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

// Standard normal PDF
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

// Inverse standard normal CDF (probit function) - approximation
function inverseNormalCDF(p: number): number {
  if (p <= 0) return -Infinity;
  if (p >= 1) return Infinity;

  // Abramowitz and Stegun approximation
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
    return (
      (q * (((((a1 * r + a2) * r + a3) * r + a4) * r + a5) * r + a6)) /
      (((((b1 * r + b2) * r + b3) * r + b4) * r + b5) * r + 1)
    );
  } else {
    r = q > 0 ? 1 - p : p;
    r = Math.sqrt(-Math.log(r));
    if (r <= 5) {
      r -= 1.6;
      return (
        (((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
        ((((d1 * r + d2) * r + d3) * r + d4) * r + 1)
      );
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
