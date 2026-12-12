/**
 * Feature Engineering for Deep Learning Portfolio Models
 * Extracts and normalizes features from market data
 */

import type { FeatureSet, DeepAllocationConfig, Weights } from "./deepTypes";
import {
  asCovarianceMatrix,
  asExpectedReturns,
  asWeights,
} from "../../utils/linearAlgebra";

/**
 * Normalization statistics
 */
export interface NormalizationStats {
  mean: Float64Array;
  std: Float64Array;
}

/**
 * Compute normalization statistics from features
 */
export function computeNormalizationStats(
  featureSets: FeatureSet[],
  config: DeepAllocationConfig,
): NormalizationStats {
  const nFeatures = getFeatureDimension(config);
  const sum = new Float64Array(nFeatures).fill(0);
  const sumSq = new Float64Array(nFeatures).fill(0);
  let count = 0;

  for (const fs of featureSets) {
    const features = extractFeatures(fs, config);
    for (let i = 0; i < nFeatures; i++) {
      sum[i] += features[i];
      sumSq[i] += features[i] * features[i];
    }
    count++;
  }

  const mean = new Float64Array(nFeatures);
  const std = new Float64Array(nFeatures);

  for (let i = 0; i < nFeatures; i++) {
    mean[i] = sum[i] / count;
    const variance = sumSq[i] / count - mean[i] * mean[i];
    std[i] = Math.sqrt(Math.max(variance, 1e-8));
  }

  return { mean, std };
}

/**
 * Normalize features using statistics
 */
export function normalizeFeatures(
  features: Float64Array,
  stats: NormalizationStats,
): Float64Array {
  const normalized = new Float64Array(features.length);
  for (let i = 0; i < features.length; i++) {
    normalized[i] = (features[i] - stats.mean[i]) / stats.std[i];
  }
  return normalized;
}

/**
 * Denormalize features
 */
export function denormalizeFeatures(
  normalized: Float64Array,
  stats: NormalizationStats,
): Float64Array {
  const features = new Float64Array(normalized.length);
  for (let i = 0; i < normalized.length; i++) {
    features[i] = normalized[i] * stats.std[i] + stats.mean[i];
  }
  return features;
}

/**
 * Get feature dimension based on config
 */
function getFeatureDimension(config: DeepAllocationConfig): number {
  const lookback = config.lookbackWindow;
  const nAssets = config.architecture.outputDim;

  switch (config.features) {
    case "returns":
      return lookback * nAssets;
    case "covariance":
      return lookback * nAssets; // Diagonal variances per timestep
    case "both":
      return lookback * nAssets * 2; // Returns + diagonal variances
    case "custom":
      return lookback * nAssets * 3; // returns, volatility, correlation
    default:
      return lookback * nAssets * 2;
  }
}

/**
 * Extract raw features from feature set
 */
export function extractFeatures(
  featureSet: FeatureSet,
  config: DeepAllocationConfig,
): Float64Array {
  const lookback = config.lookbackWindow;
  const nAssets = config.architecture.outputDim;
  const nFeatures = getFeatureDimension(config);
  const features = new Float64Array(nFeatures);

  let offset = 0;

  if (config.features === "returns" || config.features === "both") {
    // Returns: [lookback, nAssets] flattened
    const returnsLen = Math.min(lookback * nAssets, featureSet.returns.length);
    features.set(featureSet.returns.slice(0, returnsLen), offset);
    offset += lookback * nAssets;
  }

  if (config.features === "covariance" || config.features === "both") {
    // Covariance: diagonal variances for each timestep [lookback, nAssets]
    // featureSet.covariance is a single [nAssets, nAssets] matrix
    // Extract diagonal and repeat for each timestep (simplified)
    const diag = new Float64Array(nAssets);
    for (let i = 0; i < nAssets; i++) {
      diag[i] = featureSet.covariance[i * nAssets + i];
    }
    for (let t = 0; t < lookback; t++) {
      features.set(diag, offset + t * nAssets);
    }
    offset += lookback * nAssets;
  }

  if (config.features === "custom") {
    // Custom features: returns, rolling volatility, rolling correlation
    // Returns
    const returnsLen = Math.min(lookback * nAssets, featureSet.returns.length);
    features.set(featureSet.returns.slice(0, returnsLen), offset);
    offset += lookback * nAssets;

    // Rolling volatility
    const vol = computeRollingVolatility(featureSet.returns, lookback, nAssets);
    features.set(vol, offset);
    offset += lookback * nAssets;

    // Rolling correlation (flattened upper triangle)
    const corr = computeRollingCorrelation(
      featureSet.returns,
      lookback,
      nAssets,
    );
    features.set(corr, offset);
  }

  return features;
}

/**
 * Compute rolling volatility from returns
 */
function computeRollingVolatility(
  returns: Float64Array,
  lookback: number,
  nAssets: number,
): Float64Array {
  const nObs = returns.length / nAssets;
  const vol = new Float64Array(lookback * nAssets);

  // Use the last `lookback` observations
  const startObs = Math.max(0, nObs - lookback);
  const actualLookback = nObs - startObs;

  for (let t = 0; t < actualLookback; t++) {
    for (let i = 0; i < nAssets; i++) {
      // Compute rolling std of returns for asset i up to time t
      let sum = 0;
      let sumSq = 0;
      const window = Math.min(t + 1, 20); // 20-day rolling window
      for (let w = 0; w < window; w++) {
        const ret = returns[(startObs + t - w) * nAssets + i];
        sum += ret;
        sumSq += ret * ret;
      }
      const mean = sum / window;
      const variance = sumSq / window - mean * mean;
      vol[t * nAssets + i] = Math.sqrt(Math.max(variance, 1e-8));
    }
  }

  return vol;
}

/**
 * Compute rolling correlation from returns
 */
function computeRollingCorrelation(
  returns: Float64Array,
  lookback: number,
  nAssets: number,
): Float64Array {
  const nObs = returns.length / nAssets;
  const nPairs = (nAssets * (nAssets - 1)) / 2;
  const corr = new Float64Array(lookback * nPairs);

  const startObs = Math.max(0, nObs - lookback);
  const actualLookback = nObs - startObs;

  for (let t = 0; t < actualLookback; t++) {
    const window = Math.min(t + 1, 30); // 30-day rolling window
    const windowStart = startObs + t - window + 1;

    // Compute correlation matrix for this window
    const cov = new Float64Array(nAssets * nAssets);
    const mean = new Float64Array(nAssets).fill(0);

    // Compute means
    for (let i = 0; i < nAssets; i++) {
      let sum = 0;
      for (let w = 0; w < window; w++) {
        sum += returns[(windowStart + w) * nAssets + i];
      }
      mean[i] = sum / window;
    }

    // Compute covariance
    for (let i = 0; i < nAssets; i++) {
      for (let j = 0; j < nAssets; j++) {
        let sum = 0;
        for (let w = 0; w < window; w++) {
          const retI = returns[(windowStart + w) * nAssets + i] - mean[i];
          const retJ = returns[(windowStart + w) * nAssets + j] - mean[j];
          sum += retI * retJ;
        }
        cov[i * nAssets + j] = sum / (window - 1);
      }
    }

    // Extract upper triangle correlations
    let pairIdx = 0;
    for (let i = 0; i < nAssets; i++) {
      for (let j = i + 1; j < nAssets; j++) {
        const stdI = Math.sqrt(Math.max(cov[i * nAssets + i], 1e-12));
        const stdJ = Math.sqrt(Math.max(cov[j * nAssets + j], 1e-12));
        corr[t * nPairs + pairIdx] = cov[i * nAssets + j] / (stdI * stdJ);
        pairIdx++;
      }
    }
  }

  return corr;
}

/**
 * Build feature set from raw returns data
 */
export function buildFeatureSet(
  returns: Float64Array,
  nAssets: number,
  lookback: number,
  covariance?: Float64Array,
): FeatureSet {
  const nObs = returns.length / nAssets;
  const startIdx = Math.max(0, nObs - lookback) * nAssets;
  const endIdx = nObs * nAssets;

  const recentReturns = new Float64Array(endIdx - startIdx);
  recentReturns.set(returns.slice(startIdx, endIdx));

  let recentCovariance: Float64Array;
  if (covariance) {
    recentCovariance = new Float64Array(covariance);
  } else {
    // Compute sample covariance from recent returns
    const actualLookback = recentReturns.length / nAssets;
    recentCovariance = new Float64Array(nAssets * nAssets);
    const mean = new Float64Array(nAssets).fill(0);

    for (let i = 0; i < nAssets; i++) {
      let sum = 0;
      for (let t = 0; t < actualLookback; t++) {
        sum += recentReturns[t * nAssets + i];
      }
      mean[i] = sum / actualLookback;
    }

    for (let i = 0; i < nAssets; i++) {
      for (let j = 0; j < nAssets; j++) {
        let sum = 0;
        for (let t = 0; t < actualLookback; t++) {
          sum +=
            (recentReturns[t * nAssets + i] - mean[i]) *
            (recentReturns[t * nAssets + j] - mean[j]);
        }
        recentCovariance[i * nAssets + j] = sum / (actualLookback - 1);
      }
    }
  }

  return {
    returns: recentReturns,
    covariance: recentCovariance,
  };
}

/**
 * Create sliding window feature sets for training
 */
export function createSlidingWindows(
  returns: Float64Array,
  nAssets: number,
  lookback: number,
  horizon: number = 1,
  step: number = 1,
): FeatureSet[] {
  const nObs = returns.length / nAssets;
  const featureSets: FeatureSet[] = [];

  for (let i = lookback; i + horizon <= nObs; i += step) {
    const windowReturns = new Float64Array(lookback * nAssets);
    const startIdx = (i - lookback) * nAssets;
    windowReturns.set(returns.slice(startIdx, i * nAssets));

    // Compute covariance for this window
    const covariance = new Float64Array(nAssets * nAssets);
    const mean = new Float64Array(nAssets).fill(0);

    for (let j = 0; j < nAssets; j++) {
      let sum = 0;
      for (let t = 0; t < lookback; t++) {
        sum += windowReturns[t * nAssets + j];
      }
      mean[j] = sum / lookback;
    }

    for (let j = 0; j < nAssets; j++) {
      for (let k = 0; k < nAssets; k++) {
        let sum = 0;
        for (let t = 0; t < lookback; t++) {
          sum +=
            (windowReturns[t * nAssets + j] - mean[j]) *
            (windowReturns[t * nAssets + k] - mean[k]);
        }
        covariance[j * nAssets + k] = sum / (lookback - 1);
      }
    }

    featureSets.push({
      returns: windowReturns,
      covariance,
    });
  }

  return featureSets;
}

/**
 * Create target weights for supervised learning
 * Uses mean-variance optimization as target
 */
export function createTargets(
  featureSets: FeatureSet[],
  nAssets: number,
  riskAversion: number = 1.0,
): Float64Array[] {
  return featureSets.map((fs) => {
    const mean = new Float64Array(nAssets);
    for (let i = 0; i < nAssets; i++) {
      let sum = 0;
      for (let t = 0; t < fs.returns.length / nAssets; t++) {
        sum += fs.returns[t * nAssets + i];
      }
      mean[i] = sum / (fs.returns.length / nAssets);
    }

    // Simple mean-variance: w = (1/λ) * Σ⁻¹ * μ
    // Using diagonal approximation for stability
    const weights = new Float64Array(nAssets);
    for (let i = 0; i < nAssets; i++) {
      const var_i = fs.covariance[i * nAssets + i];
      weights[i] = mean[i] / (riskAversion * Math.max(var_i, 1e-6));
    }

    // Project to simplex (positive weights summing to 1)
    projectToSimplex(weights);

    // Fallback: ensure weights sum to 1 (handle edge cases)
    const sum = weights.reduce((a, b) => a + b, 0);
    if (Math.abs(sum - 1) > 1e-6) {
      // Renormalize
      if (sum > 0) {
        for (let i = 0; i < nAssets; i++) {
          weights[i] /= sum;
        }
      } else {
        // All zero: equal weights
        for (let i = 0; i < nAssets; i++) {
          weights[i] = 1 / nAssets;
        }
      }
    }

    return weights;
  });
}

/**
 * Project weights to probability simplex
 */
function projectToSimplex(weights: Float64Array): void {
  // Handle edge case: all non-positive weights
  let hasPositive = false;
  for (const w of weights) {
    if (w > 0) {
      hasPositive = true;
      break;
    }
  }
  if (!hasPositive) {
    // Assign equal weights
    for (let i = 0; i < weights.length; i++) {
      weights[i] = 1 / weights.length;
    }
    return;
  }

  // Sort descending
  const sorted = [...weights].sort((a, b) => b - a);
  let sum = 0;
  let rho = 0;

  for (let i = 0; i < sorted.length; i++) {
    sum += sorted[i];
    const t = (sum - 1) / (i + 1);
    if (sorted[i] > t) {
      rho = i + 1;
    }
  }

  const theta = (sum - 1) / rho;
  for (let i = 0; i < weights.length; i++) {
    weights[i] = Math.max(0, weights[i] - theta);
  }

  // Renormalize
  const total = weights.reduce((a, b) => a + b, 0);
  if (total > 0) {
    for (let i = 0; i < weights.length; i++) {
      weights[i] /= total;
    }
  }
}

/**
 * Apply risk constraints to weights
 */
export function applyRiskConstraints(
  weights: Float64Array,
  constraints: DeepAllocationConfig["riskConstraints"],
): Weights {
  if (!constraints) return asWeights(weights);

  const nAssets = weights.length;
  const constrained = new Float64Array(nAssets);

  // Apply min/max bounds
  for (let i = 0; i < nAssets; i++) {
    let w = weights[i];
    if (constraints.maxWeight !== undefined) {
      w = Math.min(w, constraints.maxWeight);
    }
    if (constraints.minWeight !== undefined) {
      w = Math.max(w, constraints.minWeight);
    }
    constrained[i] = w;
  }

  // Renormalize
  let sum = constrained.reduce((a, b) => a + b, 0);
  if (sum > 0) {
    for (let i = 0; i < nAssets; i++) {
      constrained[i] /= sum;
    }
  }

  // Apply leverage constraint
  if (constraints.maxLeverage !== undefined) {
    const leverage = constrained.reduce((a, b) => a + Math.abs(b), 0);
    if (leverage > constraints.maxLeverage) {
      for (let i = 0; i < nAssets; i++) {
        constrained[i] *= constraints.maxLeverage / leverage;
      }
    }
  }

  return asWeights(constrained);
}
