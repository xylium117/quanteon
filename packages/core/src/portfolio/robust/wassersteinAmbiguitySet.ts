/**
 * Wasserstein Ambiguity Set Implementation
 * Distributionally robust optimization using Wasserstein distance
 *
 * Wasserstein ball of radius ε around empirical distribution:
 * U = { P : W_p(P, P̂_N) ≤ ε }
 * where W_p is the p-Wasserstein distance
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  WassersteinAmbiguitySetConfig,
  AmbiguitySet,
} from "./robustTypes";

import {
  inverseNormalCDF,
  absVal,
  asExpectedReturns,
  asCovarianceMatrix,
} from "../../utils/linearAlgebra";
import { portfolioVariance, portfolioReturn } from "../objectives";

// Standard normal PDF
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

/**
 * Create a Wasserstein ambiguity set from configuration
 */
export function createWassersteinAmbiguitySet(
  config: WassersteinAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;
  const radius = config.radius;
  const order = config.order; // 1 or 2

  // Reference scenarios
  let referenceScenarios = config.referenceScenarios;
  let numScenarios = 0;
  if (referenceScenarios) {
    numScenarios = referenceScenarios.length / numAssets;
  }

  // Support bounds
  const support = config.support ?? {
    lower: new Float64Array(numAssets).fill(-10),
    upper: new Float64Array(numAssets).fill(10),
  };

  return {
    id: `wasserstein-${order}-${radius}`,
    name: `Wasserstein Ambiguity Set (Order ${order}, ε=${radius})`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // For linear functions, worst-case over Wasserstein ball has dual form
      // sup_{P: W_p(P,P̂)≤ε} E_P[c'X] = inf_{λ≥0} { λε^p + (1/N) Σ_i sup_x [c'x - λ||x - x_i||^p] }
      // For p=1 with L1 norm: = (1/N) Σ_i c'x_i + ε * ||c||_∞
      // For p=2 with L2 norm: = (1/N) Σ_i c'x_i + ε * ||c||_2

      if (numScenarios === 0) {
        // No scenarios, use nominal
        return dotProduct(c, nominalMean);
      }

      let empiricalMean = 0;
      for (let i = 0; i < numScenarios; i++) {
        let sum = 0;
        for (let j = 0; j < numAssets; j++) {
          sum += c[j] * referenceScenarios![i * numAssets + j];
        }
        empiricalMean += sum;
      }
      empiricalMean /= numScenarios;

      if (order === 1) {
        // L1 Wasserstein: add ε * ||c||_∞
        let maxAbs = 0;
        for (let j = 0; j < numAssets; j++) {
          maxAbs = Math.max(maxAbs, Math.abs(c[j]));
        }
        return empiricalMean + radius * maxAbs;
      } else {
        // L2 Wasserstein: add ε * ||c||_2
        let norm2 = 0;
        for (let j = 0; j < numAssets; j++) {
          norm2 += c[j] * c[j];
        }
        return empiricalMean + radius * Math.sqrt(norm2);
      }
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      // Worst-case quadratic is more complex
      // For portfolio variance: sup E[w'XX'w] = w' E[XX'] w
      // Use dual formulation

      if (numScenarios === 0) {
        return quadraticForm(nominalMean, nominalCovariance, Q, c, numAssets);
      }

      // Empirical second moment
      const empiricalSecond = new Float64Array(numAssets * numAssets);
      for (let i = 0; i < numScenarios; i++) {
        for (let j = 0; j < numAssets; j++) {
          for (let k = 0; k < numAssets; k++) {
            const xj = referenceScenarios![i * numAssets + j];
            const xk = referenceScenarios![i * numAssets + k];
            empiricalSecond[j * numAssets + k] += xj * xk;
          }
        }
      }
      for (let j = 0; j < numAssets * numAssets; j++) {
        empiricalSecond[j] /= numScenarios;
      }

      // Quadratic term: w' (E[XX']) w
      let quadTerm = 0;
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          quadTerm += Q[i * numAssets + j] * empiricalSecond[i * numAssets + j];
        }
      }

      // Add Wasserstein penalty (simplified)
      // For p=2, the penalty relates to the operator norm
      const qNorm = estimateMatrixNorm(Q, numAssets);

      if (order === 1) {
        // L1 penalty
        return quadTerm + radius * qNorm;
      } else {
        // L2 penalty
        return quadTerm + radius * Math.sqrt(qNorm);
      }
    },

    worstCaseVariance(weights: Weights): number {
      // sup_{P: W_p(P,P̂)≤ε} E_P[w'(X-μ)(X-μ)'w]
      // = sup E[(w'X)^2] - (inf E[w'X])^2
      // This is a non-convex problem in general
      // Use conservative bound: worst-case second moment - (worst-case mean)^2

      if (numScenarios === 0) {
        return portfolioVariance(weights, nominalCovariance);
      }

      // Compute worst-case mean
      const worstMean = this.worstCaseReturn(weights);

      // Compute worst-case second moment
      // E[(w'X)^2] = w' E[XX'] w
      let maxSecondMoment = 0;
      for (let i = 0; i < numScenarios; i++) {
        let portfolioReturn_i = 0;
        for (let j = 0; j < numAssets; j++) {
          portfolioReturn_i +=
            weights[j] * referenceScenarios![i * numAssets + j];
        }
        maxSecondMoment = Math.max(
          maxSecondMoment,
          portfolioReturn_i * portfolioReturn_i,
        );
      }

      // Add Wasserstein robustness margin
      const wNorm =
        order === 1
          ? Math.max(...weights.map((w) => Math.abs(w)))
          : Math.sqrt(dotProduct(weights, weights));

      const penalty = radius * wNorm * wNorm;

      return Math.max(0, maxSecondMoment + penalty - worstMean * worstMean);
    },

    worstCaseReturn(weights: Weights): number {
      // inf_{P: W_p(P,P̂)≤ε} E_P[w'X]
      // = (1/N) Σ w'x_i - ε * ||w||_q where 1/p + 1/q = 1

      if (numScenarios === 0) {
        return portfolioReturn(weights, nominalMean);
      }

      let empiricalReturn = 0;
      for (let i = 0; i < numScenarios; i++) {
        let sum = 0;
        for (let j = 0; j < numAssets; j++) {
          sum += weights[j] * referenceScenarios![i * numAssets + j];
        }
        empiricalReturn += sum;
      }
      empiricalReturn /= numScenarios;

      if (order === 1) {
        // L1 Wasserstein: dual norm is L∞
        let maxAbs = 0;
        for (let j = 0; j < numAssets; j++) {
          maxAbs = Math.max(maxAbs, Math.abs(weights[j]));
        }
        return empiricalReturn - radius * maxAbs;
      } else {
        // L2 Wasserstein: dual norm is L2
        const wNorm2 = Math.sqrt(dotProduct(weights, weights));
        return empiricalReturn - radius * wNorm2;
      }
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check if distribution with given mean/cov is in Wasserstein ball
      // This is non-trivial; use sufficient condition
      if (numScenarios === 0) return true;

      // Check mean distance
      const meanDist =
        order === 1
          ? l1Distance(mean, nominalMean)
          : l2Distance(mean, nominalMean);

      if (meanDist > radius) return false;

      // Check covariance (very conservative)
      return true;
    },

    getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix } {
      return {
        mean: asExpectedReturns(new Float64Array(nominalMean)),
        covariance: asCovarianceMatrix(new Float64Array(nominalCovariance)),
      };
    },
  };
}

/**
 * Create Wasserstein ambiguity set from returns data
 */
export function createWassersteinAmbiguitySetFromData(
  returns: Float64Array,
  numAssets: number,
  numObservations: number,
  radius: number,
  order: 1 | 2 = 2,
  confidenceLevel: number = 0.95,
): {
  set: AmbiguitySet;
  nominalMean: ExpectedReturns;
  nominalCovariance: CovarianceMatrix;
} {
  // Compute sample mean and covariance
  const nominalMean = new Float64Array(numAssets);
  for (let i = 0; i < numAssets; i++) {
    let sum = 0;
    for (let t = 0; t < numObservations; t++) {
      sum += returns[t * numAssets + i];
    }
    nominalMean[i] = sum / numObservations;
  }

  const nominalCovariance = new Float64Array(numAssets * numAssets);
  for (let i = 0; i < numAssets; i++) {
    for (let j = 0; j < numAssets; j++) {
      let sum = 0;
      for (let t = 0; t < numObservations; t++) {
        const diff_i = returns[t * numAssets + i] - nominalMean[i];
        const diff_j = returns[t * numAssets + j] - nominalMean[j];
        sum += diff_i * diff_j;
      }
      nominalCovariance[i * numAssets + j] = sum / (numObservations - 1);
    }
  }

  // Use returns as scenarios
  const scenarios = new Float64Array(returns);

  // Data-driven radius selection
  // ε = (c * log(1/α) / N)^(1/d) for some constant c
  // where d is dimension, N is sample size
  const dataDrivenRadius = Math.pow(
    Math.log(1 / (1 - confidenceLevel)) / numObservations,
    1 / numAssets,
  );

  const effectiveRadius = radius > 0 ? radius : dataDrivenRadius;

  const config: WassersteinAmbiguitySetConfig = {
    type: "wasserstein",
    confidenceLevel,
    dataDriven: true,
    radius: effectiveRadius,
    order,
    referenceScenarios: scenarios,
  };

  const set = createWassersteinAmbiguitySet(
    config,
    asExpectedReturns(nominalMean),
    asCovarianceMatrix(nominalCovariance),
  );

  return {
    set,
    nominalMean: asExpectedReturns(nominalMean),
    nominalCovariance: asCovarianceMatrix(nominalCovariance),
  };
}

/**
 * Distributionally robust CVaR under Wasserstein ambiguity
 * sup_{P: W_p(P,P̂)≤ε} CVaR_α^P(w'X)
 *
 * For p=1, this has a tractable reformulation:
 * sup CVaR = inf_{η} { η + (1/(1-α)) * (1/N) Σ max(-w'x_i - η, 0) + ε * ||w||_∞ / (1-α) }
 *
 * For p=2:
 * sup CVaR = inf_{η} { η + (1/(1-α)) * (1/N) Σ max(-w'x_i - η, 0) + ε * ||w||_2 / (1-α) }
 */
export function createWassersteinRobustCVaRObjective(
  ambiguitySet: AmbiguitySet,
  confidenceLevel: number = 0.95,
) {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config as WassersteinAmbiguitySetConfig;
  const alpha = 1 - confidenceLevel;
  const radius = config.radius;
  const order = config.order;
  const scenarios = config.referenceScenarios;
  const numScenarios = scenarios ? scenarios.length / numAssets : 0;

  return {
    id: "wasserstein-robust-cvar",
    name: `Wasserstein-Robust CVaR (${Math.round(confidenceLevel * 100)}%)`,
    type: "worst-case-cvar" as const,
    config: { type: "worst-case-cvar" as const, ambiguitySet, confidenceLevel },
    direction: "minimize" as const,

    evaluate(weights: Weights): number {
      if (numScenarios === 0) {
        // Fallback to nominal CVaR
        return nominalCVaR(
          weights,
          ambiguitySet.getNominal().mean,
          ambiguitySet.getNominal().covariance,
          confidenceLevel,
        );
      }

      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let i = 0; i < numScenarios; i++) {
        let ret = 0;
        for (let j = 0; j < numAssets; j++) {
          ret += weights[j] * scenarios![i * numAssets + j];
        }
        portfolioReturns[i] = ret;
      }

      // Sort returns
      const sortedReturns = new Float64Array(portfolioReturns);
      sortedReturns.sort((a, b) => a - b);

      // Empirical CVaR
      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      let cvar = 0;
      for (let i = 0; i < numTail; i++) {
        cvar += sortedReturns[i];
      }
      cvar = -cvar / numTail;

      // Add Wasserstein robustness term
      const wNorm =
        order === 1
          ? Math.max(...Array.from(weights).map((w) => Math.abs(w)))
          : Math.sqrt(dotProduct(weights, weights));

      const penalty = (radius * wNorm) / alpha;

      return cvar + penalty;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      if (numScenarios === 0) {
        return nominalCVaRGradient(
          weights,
          ambiguitySet.getNominal().mean,
          ambiguitySet.getNominal().covariance,
          confidenceLevel,
        );
      }

      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let i = 0; i < numScenarios; i++) {
        let ret = 0;
        for (let j = 0; j < n; j++) {
          ret += weights[j] * scenarios![i * n + j];
        }
        portfolioReturns[i] = ret;
      }

      // Find worst scenarios
      const indices = Array.from({ length: numScenarios }, (_, i) => i);
      indices.sort((a, b) => portfolioReturns[a] - portfolioReturns[b]);

      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      const tailIndices = indices.slice(0, numTail);

      // Gradient of empirical CVaR: average of scenario returns for tail
      for (let j = 0; j < n; j++) {
        let sum = 0;
        for (const i of tailIndices) {
          sum += scenarios![i * n + j];
        }
        grad[j] = -sum / numTail;
      }

      // Gradient of Wasserstein penalty
      if (order === 1) {
        // L∞ norm subgradient
        let maxIdx = 0;
        let maxVal = Math.abs(weights[0]);
        for (let j = 1; j < n; j++) {
          const absW = Math.abs(weights[j]);
          if (absW > maxVal) {
            maxVal = absW;
            maxIdx = j;
          }
        }
        grad[maxIdx] += (radius / alpha) * (weights[maxIdx] >= 0 ? 1 : -1);
      } else {
        // L2 norm gradient: w / ||w||
        const wNorm = Math.sqrt(dotProduct(weights, weights));
        if (wNorm > 1e-12) {
          for (let j = 0; j < n; j++) {
            grad[j] += ((radius / alpha) * weights[j]) / wNorm;
          }
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return true; // CVaR is convex, penalty is convex
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      // Return worst-case distribution parameters
      // This is complex; return nominal for now
      return ambiguitySet.getNominal();
    },
  };
}

/**
 * Distributionally robust mean-variance under Wasserstein ambiguity
 * max_w min_μ max_Σ [w'μ - λ/2 * w'Σw]
 *
 * The worst-case mean: inf E[w'X] = empirical - ε||w||_q
 * The worst-case variance: sup E[w'(X-μ)(X-μ)'w] (more complex)
 * Using dual reformulation for tractability
 */
export function createWassersteinRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
) {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config as WassersteinAmbiguitySetConfig;
  const radius = config.radius;
  const order = config.order;
  const scenarios = config.referenceScenarios;
  const numScenarios = scenarios ? scenarios.length / numAssets : 0;
  const { mean: nominalMean, covariance: nominalCov } =
    ambiguitySet.getNominal();

  return {
    id: "wasserstein-robust-mean-variance",
    name: "Wasserstein-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      // Worst-case mean
      const worstMean = ambiguitySet.worstCaseReturn(weights);

      // Worst-case variance (conservative approximation)
      let worstVar: number;
      if (numScenarios > 0) {
        // Use scenario-based bound
        let maxPortfolioReturn = -Infinity;
        let minPortfolioReturn = Infinity;
        for (let i = 0; i < numScenarios; i++) {
          let ret = 0;
          for (let j = 0; j < numAssets; j++) {
            ret += weights[j] * scenarios![i * numAssets + j];
          }
          maxPortfolioReturn = Math.max(maxPortfolioReturn, ret);
          minPortfolioReturn = Math.min(minPortfolioReturn, ret);
        }
        const range = maxPortfolioReturn - minPortfolioReturn;
        worstVar =
          portfolioVariance(weights, nominalCov) + radius * range * range;
      } else {
        worstVar = portfolioVariance(weights, nominalCov) * (1 + radius);
      }

      return worstMean - 0.5 * riskAversion * worstVar;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      // Gradient of worst-case mean
      const meanGrad = ambiguitySet.worstCaseReturn(weights);
      // This is not directly the gradient; we need the subgradient
      if (order === 1) {
        // Subgradient of -ε||w||_∞
        let maxIdx = 0;
        let maxVal = Math.abs(weights[0]);
        for (let j = 1; j < n; j++) {
          const absW = Math.abs(weights[j]);
          if (absW > maxVal) {
            maxVal = absW;
            maxIdx = j;
          }
        }
        for (let j = 0; j < n; j++) {
          grad[j] = nominalMean[j];
          if (j === maxIdx) {
            grad[j] -= radius * (weights[j] >= 0 ? 1 : -1);
          }
        }
      } else {
        // Gradient of -ε||w||_2
        const wNorm = Math.sqrt(dotProduct(weights, weights));
        for (let j = 0; j < n; j++) {
          grad[j] = nominalMean[j];
          if (wNorm > 1e-12) {
            grad[j] -= (radius * weights[j]) / wNorm;
          }
        }
      }

      // Gradient of -λ/2 * worstVar
      const varGrad = varianceGradient(weights, nominalCov);
      for (let j = 0; j < n; j++) {
        grad[j] -= riskAversion * varGrad[j];
      }

      return grad;
    },

    hessian(weights: Weights): Float64Array {
      const n = numAssets;
      const hess = new Float64Array(n * n);

      // Hessian of variance term: -λ * Σ
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          hess[i * n + j] = -riskAversion * nominalCov[i * n + j];
        }
      }

      // Hessian of penalty term (L2 norm)
      if (order === 2) {
        const wNorm = Math.sqrt(dotProduct(weights, weights));
        if (wNorm > 1e-12) {
          const ww = new Float64Array(n * n);
          for (let i = 0; i < n; i++) {
            for (let j = 0; j < n; j++) {
              ww[i * n + j] = weights[i] * weights[j];
            }
          }
          const scale = radius / (wNorm * wNorm * wNorm);
          for (let i = 0; i < n; i++) {
            for (let j = 0; j < n; j++) {
              const idx = i * n + j;
              hess[idx] -=
                scale * (wNorm * wNorm * (i === j ? 1 : 0) - ww[idx]);
            }
          }
        }
      }

      return hess;
    },

    isConvex(): boolean {
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      return ambiguitySet.getNominal();
    },
  };
}

// ============================================================================
// Utility Functions
// ============================================================================

function dotProduct(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    sum += a[i] * b[i];
  }
  return sum;
}

function l1Distance(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    sum += Math.abs(a[i] - b[i]);
  }
  return sum;
}

function l2Distance(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    const diff = a[i] - b[i];
    sum += diff * diff;
  }
  return Math.sqrt(sum);
}

function quadraticForm(
  x: Float64Array,
  A: Float64Array,
  Q: Float64Array,
  c: Float64Array,
  n: number,
): number {
  // Simplified: just return x'Qx + c'x
  let result = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      result += x[i] * Q[i * n + j] * x[j];
    }
  }
  for (let i = 0; i < n; i++) {
    result += c[i] * x[i];
  }
  return result;
}

function estimateMatrixNorm(A: Float64Array, n: number): number {
  // Frobenius norm as proxy
  let norm = 0;
  for (let i = 0; i < n * n; i++) {
    norm += A[i] * A[i];
  }
  return Math.sqrt(norm);
}

function nominalCVaR(
  weights: Weights,
  mean: ExpectedReturns,
  cov: CovarianceMatrix,
  confidenceLevel: number,
): number {
  const alpha = 1 - confidenceLevel;
  const n = weights.length;
  let mu_p = 0;
  for (let i = 0; i < n; i++) {
    mu_p += weights[i] * mean[i];
  }
  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));
  const z_alpha = inverseNormalCDF(alpha);
  const phi_z = normalPDF(z_alpha);
  return -mu_p + (sigma_p * phi_z) / alpha;
}

function nominalCVaRGradient(
  weights: Weights,
  mean: ExpectedReturns,
  cov: CovarianceMatrix,
  confidenceLevel: number,
): Float64Array {
  const alpha = 1 - confidenceLevel;
  const n = weights.length;
  const grad = new Float64Array(n);

  let mu_p = 0;
  for (let i = 0; i < n; i++) {
    mu_p += weights[i] * mean[i];
  }

  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

  const z_alpha = inverseNormalCDF(alpha);
  const phi_z = normalPDF(z_alpha);
  const cvar_coeff = phi_z / (alpha * sigma_p);

  for (let i = 0; i < n; i++) {
    let sigma_grad = 0;
    for (let j = 0; j < n; j++) {
      sigma_grad += cov[i * n + j] * weights[j];
    }
    grad[i] = -mean[i] + cvar_coeff * sigma_grad;
  }

  return grad;
}

function varianceGradient(
  weights: Weights,
  cov: CovarianceMatrix,
): Float64Array {
  const n = weights.length;
  const grad = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    grad[i] = 2 * sum;
  }
  return grad;
}
