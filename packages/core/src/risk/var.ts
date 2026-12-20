/**
 * Value at Risk (VaR) Calculations
 *
 * Implements multiple VaR estimation methods:
 * - Historical VaR (non-parametric)
 * - Parametric VaR (assuming normal distribution)
 * - Bootstrap confidence intervals for VaR estimates
 */

import type { RiskMetrics } from '../types';

/**
 * Configuration options for VaR calculation
 */
export interface VaROptions {
  /** Confidence level (e.g., 0.95 for 95% VaR) */
  confidence: number;
  /** Number of bootstrap samples for confidence intervals */
  bootstrapSamples?: number;
  /** Seed for bootstrap reproducibility */
  bootstrapSeed?: number;
}

/**
 * Result of VaR calculation with confidence intervals
 */
export interface VaRResult {
  /** The VaR estimate (positive number representing loss) */
  var: number;
  /** Lower bound of confidence interval */
  ciLower: number;
  /** Upper bound of confidence interval */
  ciUpper: number;
  /** Confidence level used */
  confidence: number;
  /** Number of samples used */
  sampleSize: number;
  /** Standard error of the VaR estimate */
  standardError: number;
}

/**
 * Calculates Value at Risk using the historical (empirical) method.
 * This is a non-parametric approach that uses the empirical quantile of the loss distribution.
 *
 * @param samples - Array of P&L samples (positive = profit, negative = loss)
 * @param confidence - Confidence level (e.g., 0.95, 0.99)
 * @returns VaR as a positive number representing the maximum loss at the given confidence level
 */
export function calculateVaRHistorical(samples: number[], confidence: number): number {
  if (samples.length === 0) {
    throw new Error('Cannot calculate VaR on empty sample array');
  }
  if (confidence <= 0 || confidence >= 1) {
    throw new Error('Confidence must be between 0 and 1');
  }

  // Sort samples ascending (most negative first = worst losses)
  const sorted = [...samples].sort((a, b) => a - b);

  // VaR at confidence level alpha is the (1-alpha) quantile of the loss distribution
  // For 95% VaR, we want the 5th percentile of P&L (which is a loss)
  const alpha = 1 - confidence;
  const index = Math.ceil(alpha * sorted.length) - 1;
  const clampedIndex = Math.max(0, Math.min(index, sorted.length - 1));

  // Return as positive number (loss amount)
  return -sorted[clampedIndex];
}

/**
 * Calculates Value at Risk using the parametric (variance-covariance) method.
 * Assumes returns follow a normal distribution.
 *
 * @param mean - Mean of the P&L distribution
 * @param std - Standard deviation of the P&L distribution
 * @param confidence - Confidence level (e.g., 0.95, 0.99)
 * @returns VaR as a positive number
 */
export function calculateVaRParametric(mean: number, std: number, confidence: number): number {
  if (std < 0) {
    throw new Error('Standard deviation must be non-negative');
  }
  if (confidence <= 0 || confidence >= 1) {
    throw new Error('Confidence must be between 0 and 1');
  }

  // For normal distribution, z-score at confidence level
  // VaR = -mean + z * std (positive loss convention)
  const z = inverseNormalCDF(confidence);
  const varValue = -mean + z * std;

  return Math.max(0, varValue);
}

/**
 * Calculates Value at Risk with bootstrap confidence intervals.
 * Uses the historical method with resampling to estimate uncertainty.
 *
 * @param samples - Array of P&L samples
 * @param confidence - Confidence level for VaR
 * @param options - Bootstrap options
 * @returns VaRResult with estimate and confidence intervals
 */
export function calculateVaR(
  samples: number[],
  confidence: number,
  options: VaROptions = { confidence }
): VaRResult {
  if (samples.length === 0) {
    throw new Error('Cannot calculate VaR on empty sample array');
  }

  const bootstrapSamples = options.bootstrapSamples ?? 1000;
  const pointEstimate = calculateVaRHistorical(samples, confidence);

  // Bootstrap to get confidence intervals
  const bootstrapEstimates: number[] = [];
  const rng = createBootstrapRNG(options.bootstrapSeed);

  for (let i = 0; i < bootstrapSamples; i++) {
    const resampled = resampleWithReplacement(samples, rng);
    const bootstrapVar = calculateVaRHistorical(resampled, confidence);
    bootstrapEstimates.push(bootstrapVar);
  }

  // Calculate confidence intervals from bootstrap distribution
  const alpha = 1 - confidence;
  bootstrapEstimates.sort((a, b) => a - b);
  const ciLower = bootstrapEstimates[Math.floor(alpha / 2 * bootstrapSamples)];
  const ciUpper = bootstrapEstimates[Math.ceil((1 - alpha / 2) * bootstrapSamples) - 1];

  // Standard error of the bootstrap distribution
  const bootstrapMean = bootstrapEstimates.reduce((a, b) => a + b, 0) / bootstrapSamples;
  const bootstrapVar = bootstrapEstimates.reduce((sum, x) => sum + (x - bootstrapMean) ** 2, 0) / (bootstrapSamples - 1);
  const standardError = Math.sqrt(bootstrapVar);

  return {
    var: pointEstimate,
    ciLower,
    ciUpper,
    confidence,
    sampleSize: samples.length,
    standardError,
  };
}

/**
 * Calculates VaR using Cornish-Fisher expansion for non-normal distributions.
 * Accounts for skewness and kurtosis in the return distribution.
 *
 * @param samples - Array of P&L samples
 * @param confidence - Confidence level
 * @returns VaR with higher-moment adjustment
 */
export function calculateVaRCornishFisher(samples: number[], confidence: number): number {
  if (samples.length < 4) {
    throw new Error('Need at least 4 samples for Cornish-Fisher expansion');
  }

  const n = samples.length;
  const mean = samples.reduce((a, b) => a + b, 0) / n;
  const variance = samples.reduce((sum, x) => sum + (x - mean) ** 2, 0) / (n - 1);
  const std = Math.sqrt(variance);

  if (std === 0) return 0;

  // Calculate skewness and excess kurtosis
  const skewness = samples.reduce((sum, x) => sum + ((x - mean) / std) ** 3, 0) / n;
  const kurtosis = samples.reduce((sum, x) => sum + ((x - mean) / std) ** 4, 0) / n - 3;

  // Left-tail quantile z_alpha = Phi^{-1}(1 - confidence) < 0 so negative skewness increases VaR
  const z = inverseNormalCDF(1 - confidence);

  // Cornish-Fisher expansion for quantile
  const z_cf = z +
    (z ** 2 - 1) * skewness / 6 +
    (z ** 3 - 3 * z) * kurtosis / 24 -
    (2 * z ** 3 - 5 * z) * skewness ** 2 / 36;

  const varValue = -(mean + z_cf * std);
  return Math.max(0, varValue);
}

/**
 * Inverse CDF (quantile function) of standard normal distribution.
 * Uses the Beasley-Springer-Moro algorithm for high accuracy.
 */
function inverseNormalCDF(p: number): number {
  if (p <= 0 || p >= 1) {
    throw new Error('Probability must be between 0 and 1');
  }

  // Coefficients for rational approximation
  const a = [
    -3.969683028665376e+01,  2.209460984245205e+02, -2.759285104469687e+02,
    1.383577518672690e+02, -3.066479806614716e+01,  2.506628277459239e+00
  ];
  const b = [
    -5.447609879822406e+01,  1.615858368580409e+02, -1.556989798598866e+02,
    6.680131188771972e+01, -1.328068155288572e+01
  ];
  const c = [
    -7.784894002430293e-03, -3.223964580411365e-01, -2.400758277161838e+00,
    -2.549732539343734e+00,  4.374664141464968e+00,  2.938163982698783e+00
  ];
  const d = [
    7.784695709041462e-03,  3.224671290700398e-01,  2.445134137142996e+00,
    3.754408661907416e+00
  ];

  const pLow = 0.02425;
  const pHigh = 1 - pLow;

  let q: number, r: number;

  if (p < pLow) {
    // Rational approximation for lower region
    q = Math.sqrt(-2 * Math.log(p));
    return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
           ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  } else if (p > pHigh) {
    // Rational approximation for upper region
    q = Math.sqrt(-2 * Math.log(1 - p));
    return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
            ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  } else {
    // Rational approximation for central region
    q = p - 0.5;
    r = q * q;
    return (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q /
           (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1);
  }
}

/**
 * Creates a seeded RNG for bootstrap sampling.
 */
function createBootstrapRNG(seed?: number): () => number {
  let state = (seed ?? Date.now()) >>> 0;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

/**
 * Resamples an array with replacement using the provided RNG.
 */
function resampleWithReplacement<T>(array: T[], rng: () => number): T[] {
  const n = array.length;
  const result = new Array<T>(n);
  for (let i = 0; i < n; i++) {
    const idx = Math.floor(rng() * n);
    result[i] = array[idx];
  }
  return result;
}

/**
 * Calculates Component VaR for portfolio decomposition.
 * Returns the marginal contribution of each asset to portfolio VaR.
 *
 * @param portfolioSamples - Portfolio P&L samples
 * @param assetSamples - Map of asset name to its P&L samples
 * @param confidence - Confidence level
 * @returns Map of asset name to component VaR
 */
export function calculateComponentVaR(
  portfolioSamples: number[],
  assetSamples: Map<string, number[]>,
  confidence: number
): Map<string, number> {
  const portfolioVar = calculateVaRHistorical(portfolioSamples, confidence);
  const components = new Map<string, number>();

  // Marginal VaR approximation using finite differences
  const epsilon = 0.001;
  for (const [asset, samples] of assetSamples) {
    // Create slightly perturbed portfolio
    const perturbedSamples = portfolioSamples.map((p, i) => p + epsilon * samples[i]);
    const perturbedVar = calculateVaRHistorical(perturbedSamples, confidence);
    const marginalVar = (perturbedVar - portfolioVar) / epsilon;
    components.set(asset, marginalVar);
  }

  return components;
}