/**
 * Box Ambiguity Set Implementation
 * Independent bounds on mean returns and covariance elements
 *
 * For mean: μ_i ∈ [μ̂_i - δ_i, μ̂_i + δ_i]
 * For covariance: Σ_ij ∈ [Σ̂_ij - Δ_ij, Σ̂_ij + Δ_ij] with Δ_ij = γ * sqrt(Σ̂_ii * Σ̂_jj)
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  BoxAmbiguitySetConfig,
  AmbiguitySet,
} from "./robustTypes";

import {
  inverseNormalCDF,
  asCovarianceMatrix,
  asExpectedReturns,
  asWeights,
} from "../../utils/linearAlgebra";

/**
 * Create a box ambiguity set from configuration
 */
export function createBoxAmbiguitySet(
  config: BoxAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;

  // Default bounds if not provided
  const meanLower =
    config.meanBounds?.[0] ??
    computeDefaultMeanLower(
      nominalMean,
      nominalCovariance,
      config.confidenceLevel,
      numAssets,
    );
  const meanUpper =
    config.meanBounds?.[1] ??
    computeDefaultMeanUpper(
      nominalMean,
      nominalCovariance,
      config.confidenceLevel,
      numAssets,
    );

  const covMultiplier = config.covMultiplier ?? 1.0;
  const [corrLower, corrUpper] = config.correlationBounds ?? [-0.99, 0.99];

  // Pre-compute covariance bounds
  const covLower = new Float64Array(numAssets * numAssets);
  const covUpper = new Float64Array(numAssets * numAssets);

  for (let i = 0; i < numAssets; i++) {
    for (let j = 0; j < numAssets; j++) {
      const idx = i * numAssets + j;
      const nominal = nominalCovariance[idx];
      const std_i = Math.sqrt(
        Math.max(nominalCovariance[i * numAssets + i], 1e-12),
      );
      const std_j = Math.sqrt(
        Math.max(nominalCovariance[j * numAssets + j], 1e-12),
      );

      if (i === j) {
        // Variance bounds: multiplier on diagonal
        covLower[idx] = nominal / covMultiplier;
        covUpper[idx] = nominal * covMultiplier;
      } else {
        // Correlation bounds
        const maxCorr = corrUpper;
        const minCorr = corrLower;
        covLower[idx] = minCorr * std_i * std_j;
        covUpper[idx] = maxCorr * std_i * std_j;
      }
    }
  }

  return {
    id: `box-${config.confidenceLevel}`,
    name: `Box Ambiguity Set (${Math.round(config.confidenceLevel * 100)}%)`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // sup_{μ∈U} c'μ = Σ c_i * (c_i >= 0 ? μ_upper_i : μ_lower_i)
      let result = 0;
      for (let i = 0; i < numAssets; i++) {
        result += c[i] * (c[i] >= 0 ? meanUpper[i] : meanLower[i]);
      }
      return result;
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      // sup_{Σ∈U} w'Qw + c'w for w = weights
      // For box uncertainty on Σ, this is complex. Use conservative bound.
      let result = 0;
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          const idx = i * numAssets + j;
          const q = Q[idx];
          if (q > 0) {
            result += q * covUpper[idx];
          } else if (q < 0) {
            result += q * covLower[idx];
          }
        }
      }
      // Add linear term worst case
      for (let i = 0; i < numAssets; i++) {
        result += c[i] * (c[i] >= 0 ? meanUpper[i] : meanLower[i]);
      }
      return result;
    },

    worstCaseVariance(weights: Weights): number {
      // sup_{Σ∈U} w'Σw
      // For box uncertainty on correlations and variance multipliers
      let maxVar = 0;
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          const idx = i * numAssets + j;
          const wiwj = weights[i] * weights[j];
          if (wiwj >= 0) {
            maxVar += wiwj * covUpper[idx];
          } else {
            maxVar += wiwj * covLower[idx];
          }
        }
      }
      return maxVar;
    },

    worstCaseReturn(weights: Weights): number {
      // inf_{μ∈U} w'μ = Σ w_i * (w_i >= 0 ? μ_lower_i : μ_upper_i)
      let result = 0;
      for (let i = 0; i < numAssets; i++) {
        result += weights[i] * (weights[i] >= 0 ? meanLower[i] : meanUpper[i]);
      }
      return result;
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check mean bounds
      for (let i = 0; i < numAssets; i++) {
        if (mean[i] < meanLower[i] || mean[i] > meanUpper[i]) {
          return false;
        }
      }
      // Check covariance bounds
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          const idx = i * numAssets + j;
          if (
            covariance[idx] < covLower[idx] ||
            covariance[idx] > covUpper[idx]
          ) {
            return false;
          }
        }
      }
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
 * Compute default mean lower bounds using statistical confidence intervals
 */
function computeDefaultMeanLower(
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
  confidenceLevel: number,
  numAssets: number,
): Float64Array {
  const lower = new Float64Array(numAssets);
  const alpha = 1 - confidenceLevel;
  const z = inverseNormalCDF(1 - alpha / 2); // Two-sided

  for (let i = 0; i < numAssets; i++) {
    const var_i = nominalCovariance[i * numAssets + i];
    const std_err = Math.sqrt(Math.max(var_i, 1e-12));
    // Assuming 252 trading days for annualization, adjust as needed
    const effectiveN = 252; // This should come from data
    lower[i] = nominalMean[i] - (z * std_err) / Math.sqrt(effectiveN);
  }
  return lower;
}

/**
 * Compute default mean upper bounds using statistical confidence intervals
 */
function computeDefaultMeanUpper(
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
  confidenceLevel: number,
  numAssets: number,
): Float64Array {
  const upper = new Float64Array(numAssets);
  const alpha = 1 - confidenceLevel;
  const z = inverseNormalCDF(1 - alpha / 2); // Two-sided

  for (let i = 0; i < numAssets; i++) {
    const var_i = nominalCovariance[i * numAssets + i];
    const std_err = Math.sqrt(Math.max(var_i, 1e-12));
    const effectiveN = 252;
    upper[i] = nominalMean[i] + (z * std_err) / Math.sqrt(effectiveN);
  }
  return upper;
}

/**
 * Create box ambiguity set from returns data
 */
export function createBoxAmbiguitySetFromData(
  returns: Float64Array,
  numAssets: number,
  numObservations: number,
  confidenceLevel: number = 0.95,
  covMultiplier: number = 1.5,
): {
  set: AmbiguitySet;
  nominalMean: ExpectedReturns;
  nominalCovariance: CovarianceMatrix;
} {
  // Compute sample mean
  const nominalMeanData = new Float64Array(numAssets);
  for (let i = 0; i < numAssets; i++) {
    let sum = 0;
    for (let t = 0; t < numObservations; t++) {
      sum += returns[t * numAssets + i];
    }
    nominalMeanData[i] = sum / numObservations;
  }
  const nominalMean = asExpectedReturns(nominalMeanData);

  // Compute sample covariance
  const nominalCovariance = asCovarianceMatrix(
    new Float64Array(numAssets * numAssets),
  );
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

  // Create config
  const config: BoxAmbiguitySetConfig = {
    type: "box",
    confidenceLevel,
    dataDriven: true,
    covMultiplier,
    correlationBounds: [-0.99, 0.99],
  };

  const set = createBoxAmbiguitySet(config, nominalMean, nominalCovariance);

  return { set, nominalMean, nominalCovariance };
}

/**
 * Worst-case mean-variance objective under box uncertainty
 * max_w min_μ max_Σ [w'μ - λ/2 * w'Σw]
 * = max_w [ min_μ w'μ - λ/2 * max_Σ w'Σw ]
 */
export function createBoxRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
) {
  return {
    id: "box-robust-mean-variance",
    name: "Box-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      const worstReturn = ambiguitySet.worstCaseReturn(weights);
      const worstVariance = ambiguitySet.worstCaseVariance(weights);
      return worstReturn - 0.5 * riskAversion * worstVariance;
    },

    gradient(weights: Weights): Float64Array {
      const n = weights.length;
      const grad = new Float64Array(n);

      // Gradient of worst-case return
      const { mean: nominalMean } = ambiguitySet.getNominal();
      const config = ambiguitySet.config as BoxAmbiguitySetConfig;

      // For box set, worst-case mean uses bounds based on weight signs
      // This is subgradient at points where weight = 0
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        // Subgradient of worst-case return
        if (w > 0) {
          // Uses lower bound
          grad[i] = config.meanBounds
            ? config.meanBounds[0][i]
            : nominalMean[i];
        } else if (w < 0) {
          // Uses upper bound
          grad[i] = config.meanBounds
            ? config.meanBounds[1][i]
            : nominalMean[i];
        } else {
          // At zero, subgradient is interval [lower, upper]
          // Use nominal as representative
          grad[i] = nominalMean[i];
        }
      }

      // Gradient of worst-case variance
      // ∂/∂w_k max_Σ w'Σw = 2 * (Σ_worst * w)_k where Σ_worst uses bounds based on w_i * w_j signs
      // This is complex; use nominal covariance scaled by multiplier as approximation
      const { covariance: nominalCov } = ambiguitySet.getNominal();
      const multiplier = config.covMultiplier ?? 1.0;

      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          const cov_val = nominalCov[idx];
          const std_i = Math.sqrt(Math.max(nominalCov[i * n + i], 1e-12));
          const std_j = Math.sqrt(Math.max(nominalCov[j * n + j], 1e-12));
          const corr = cov_val / (std_i * std_j);

          // Worst-case correlation
          let worstCorr = corr;
          if (weights[i] * weights[j] >= 0) {
            worstCorr = Math.min(
              config.correlationBounds?.[1] ?? 0.99,
              Math.max(corr, 0),
            );
          } else {
            worstCorr = Math.max(
              config.correlationBounds?.[0] ?? -0.99,
              Math.min(corr, 0),
            );
          }

          let worstCov = worstCorr * std_i * std_j;
          if (i === j) {
            worstCov = cov_val * multiplier;
          }

          sum += worstCov * weights[j];
        }
        grad[i] -= riskAversion * sum;
      }

      return grad;
    },

    hessian(weights: Weights): Float64Array {
      const n = weights.length;
      const hess = new Float64Array(n * n);
      const { covariance: nominalCov } = ambiguitySet.getNominal();
      const multiplier =
        (ambiguitySet.config as BoxAmbiguitySetConfig).covMultiplier ?? 1.0;
      const corrBounds = (ambiguitySet.config as BoxAmbiguitySetConfig)
        .correlationBounds ?? [-0.99, 0.99];

      // Approximate Hessian using worst-case covariance matrix
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          const cov_val = nominalCov[idx];
          const std_i = Math.sqrt(Math.max(nominalCov[i * n + i], 1e-12));
          const std_j = Math.sqrt(Math.max(nominalCov[j * n + j], 1e-12));
          const corr = cov_val / (std_i * std_j);

          let worstCorr = corr;
          if (weights[i] * weights[j] >= 0) {
            worstCorr = Math.min(corrBounds[1], Math.max(corr, 0));
          } else {
            worstCorr = Math.max(corrBounds[0], Math.min(corr, 0));
          }

          let worstCov = worstCorr * std_i * std_j;
          if (i === j) {
            worstCov = cov_val * multiplier;
          }

          hess[idx] = -riskAversion * worstCov;
        }
      }

      return hess;
    },

    isConvex(): boolean {
      // The negative of worst-case mean-variance is convex
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      const n = weights.length;
      const { mean: nominalMean, covariance: nominalCov } =
        ambiguitySet.getNominal();
      const config = ambiguitySet.config as BoxAmbiguitySetConfig;

      const worstMeanData = new Float64Array(n);
      const worstCovData = new Float64Array(n * n);
      const multiplier = config.covMultiplier ?? 1.0;
      const corrBounds = config.correlationBounds ?? [-0.99, 0.99];

      // Worst-case mean
      for (let i = 0; i < n; i++) {
        worstMeanData[i] =
          weights[i] >= 0
            ? (config.meanBounds?.[0] ?? nominalMean)[i]
            : (config.meanBounds?.[1] ?? nominalMean)[i];
      }

      // Worst-case covariance
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          const cov_val = nominalCov[idx];
          const std_i = Math.sqrt(Math.max(nominalCov[i * n + i], 1e-12));
          const std_j = Math.sqrt(Math.max(nominalCov[j * n + j], 1e-12));
          const corr = cov_val / (std_i * std_j);

          let worstCorr = corr;
          if (weights[i] * weights[j] >= 0) {
            worstCorr = Math.min(corrBounds[1], Math.max(corr, 0));
          } else {
            worstCorr = Math.max(corrBounds[0], Math.min(corr, 0));
          }

          if (i === j) {
            worstCovData[idx] = cov_val * multiplier;
          } else {
            worstCovData[idx] = worstCorr * std_i * std_j;
          }
        }
      }

      return {
        mean: asExpectedReturns(worstMeanData),
        covariance: asCovarianceMatrix(worstCovData),
      };
    },
  };
}
