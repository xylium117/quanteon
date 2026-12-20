/**
 * Conditional Value at Risk (CVaR) / Expected Shortfall Calculations
 *
 * Implements CVaR (Expected Shortfall) estimation with:
 * - Historical (empirical) method
 * - Parametric method (normal distribution)
 * - Confidence intervals via bootstrap
 * - Tail expectation calculations
 */

import type { RiskMetrics } from '../types';

/**
 * Configuration options for CVaR calculation
 */
export interface CVaROptions {
  /** Confidence level (e.g., 0.95 for 95% CVaR) */
  confidence: number;
  /** Number of bootstrap samples for confidence intervals */
  bootstrapSamples?: number;
  /** Seed for bootstrap reproducibility */
  bootstrapSeed?: number;
}

/**
 * Result of CVaR calculation with confidence intervals
 */
export interface CVaRResult {
  /** The CVaR/ES estimate (positive number representing expected loss beyond VaR) */
  cvar: number;
  /** Lower bound of confidence interval */
  ciLower: number;
  /** Upper bound of confidence interval */
  ciUpper: number;
  /** Confidence level used */
  confidence: number;
  /** Number of samples used */
  sampleSize: number;
  /** Standard error of the CVaR estimate */
  standardError: number;
  /** Number of tail observations used */
  tailCount: number;
}

/**
 * Calculates Conditional Value at Risk (CVaR) / Expected Shortfall using the historical method.
 * CVaR is the expected loss given that the loss exceeds VaR.
 *
 * @param samples - Array of P&L samples (positive = profit, negative = loss)
 * @param confidence - Confidence level (e.g., 0.95, 0.99)
 * @returns CVaR as a positive number representing expected tail loss
 */
export function calculateCVaR(samples: number[], confidence: number): number {
  if (samples.length === 0) {
    throw new Error('Cannot calculate CVaR on empty sample array');
  }
  if (confidence <= 0 || confidence >= 1) {
    throw new Error('Confidence must be between 0 and 1');
  }

  // Sort samples ascending (most negative first = worst losses)
  const sorted = [...samples].sort((a, b) => a - b);

  // Find the VaR threshold (same as historical VaR)
  const alpha = 1 - confidence;
  const varIndex = Math.ceil(alpha * sorted.length) - 1;
  const clampedVarIndex = Math.max(0, Math.min(varIndex, sorted.length - 1));
  const varThreshold = sorted[clampedVarIndex];

  // CVaR is the average of all losses worse than VaR
  const tailLosses = sorted.slice(0, clampedVarIndex + 1);

  if (tailLosses.length === 0) {
    // Edge case: no samples in tail, return VaR
    return -varThreshold;
  }

  const tailMean = tailLosses.reduce((a, b) => a + b, 0) / tailLosses.length;
  return -tailMean; // Return as positive (loss amount)
}

/**
 * Alias for calculateCVaR - Expected Shortfall is synonymous with CVaR
 */
export function calculateES(samples: number[], confidence: number): number {
  return calculateCVaR(samples, confidence);
}

/**
 * Calculates CVaR using the parametric method assuming normal distribution.
 * For normal distribution: ES = -μ + σ * φ(z_α) / (1 - α)
 * where φ is the standard normal PDF and z_α is the α-quantile.
 *
 * @param mean - Mean of the P&L distribution
 * @param std - Standard deviation of the P&L distribution
 * @param confidence - Confidence level
 * @returns Parametric CVaR
 */
export function calculateCVaRParametric(mean: number, std: number, confidence: number): number {
  if (std < 0) {
    throw new Error('Standard deviation must be non-negative');
  }
  if (confidence <= 0 || confidence >= 1) {
    throw new Error('Confidence must be between 0 and 1');
  }

  if (std === 0) return 0;

  const alpha = 1 - confidence;
  const z = inverseNormalCDF(confidence);

  // Standard normal PDF at z
  const phi = Math.exp(-0.5 * z * z) / Math.sqrt(2 * Math.PI);

  // ES for normal distribution (positive loss convention)
  const es = -mean + (std * phi) / alpha;
  return Math.max(0, es);
}

/**
 * Calculates CVaR with bootstrap confidence intervals.
 *
 * @param samples - Array of P&L samples
 * @param confidence - Confidence level for CVaR
 * @param options - Bootstrap options
 * @returns CVaRResult with estimate and confidence intervals
 */
export function calculateCVaRWithCI(
  samples: number[],
  confidence: number,
  options: CVaROptions = { confidence }
): CVaRResult {
  if (samples.length === 0) {
    throw new Error('Cannot calculate CVaR on empty sample array');
  }

  const bootstrapSamples = options.bootstrapSamples ?? 1000;
  const pointEstimate = calculateCVaR(samples, confidence);

  // Count tail observations for reference
  const sorted = [...samples].sort((a, b) => a - b);
  const alpha = 1 - confidence;
  const varIndex = Math.ceil(alpha * sorted.length) - 1;
  const clampedVarIndex = Math.max(0, Math.min(varIndex, sorted.length - 1));
  const tailCount = clampedVarIndex + 1;

  // Bootstrap to get confidence intervals
  const bootstrapEstimates: number[] = [];
  const rng = createBootstrapRNG(options.bootstrapSeed);

  for (let i = 0; i < bootstrapSamples; i++) {
    const resampled = resampleWithReplacement(samples, rng);
    const bootstrapCvar = calculateCVaR(resampled, confidence);
    bootstrapEstimates.push(bootstrapCvar);
  }

  // Calculate confidence intervals from bootstrap distribution
  bootstrapEstimates.sort((a, b) => a - b);
  const ciLower = bootstrapEstimates[Math.floor(alpha / 2 * bootstrapSamples)];
  const ciUpper = bootstrapEstimates[Math.ceil((1 - alpha / 2) * bootstrapSamples) - 1];

  // Standard error of the bootstrap distribution
  const bootstrapMean = bootstrapEstimates.reduce((a, b) => a + b, 0) / bootstrapSamples;
  const bootstrapVar = bootstrapEstimates.reduce((sum, x) => sum + (x - bootstrapMean) ** 2, 0) / (bootstrapSamples - 1);
  const standardError = Math.sqrt(bootstrapVar);

  return {
    cvar: pointEstimate,
    ciLower,
    ciUpper,
    confidence,
    sampleSize: samples.length,
    standardError,
    tailCount,
  };
}

/**
 * Calculates tail expectation at multiple confidence levels.
 * Useful for generating tail risk reports.
 *
 * @param samples - Array of P&L samples
 * @param confidenceLevels - Array of confidence levels (e.g., [0.90, 0.95, 0.99])
 * @returns Map of confidence level to tail expectation (ES)
 */
export function calculateTailExpectations(
  samples: number[],
  confidenceLevels: number[]
): Map<number, number> {
  const result = new Map<number, number>();

  for (const confidence of confidenceLevels) {
    if (confidence > 0 && confidence < 1) {
      result.set(confidence, calculateCVaR(samples, confidence));
    }
  }

  return result;
}

/**
 * Calculates the Expected Shortfall contribution of individual positions/portfolios.
 * Useful for portfolio risk decomposition.
 *
 * @param portfolioSamples - Total portfolio P&L samples
 * @param componentSamples - Map of component name to its P&L samples
 * @param confidence - Confidence level
 * @returns Map of component name to its ES contribution
 */
export function calculateComponentES(
  portfolioSamples: number[],
  componentSamples: Map<string, number[]>,
  confidence: number
): Map<string, number> {
  // Get portfolio VaR threshold
  const sorted = [...portfolioSamples].sort((a, b) => a - b);
  const alpha = 1 - confidence;
  const varIndex = Math.ceil(alpha * sorted.length) - 1;
  const clampedVarIndex = Math.max(0, Math.min(varIndex, sorted.length - 1));
  const varThreshold = sorted[clampedVarIndex];

  // Identify tail scenarios (where portfolio loss exceeds VaR)
  const tailIndices: number[] = [];
  for (let i = 0; i < portfolioSamples.length; i++) {
    if (portfolioSamples[i] <= varThreshold) {
      tailIndices.push(i);
    }
  }

  if (tailIndices.length === 0) {
    // No tail scenarios, return zeros
    const result = new Map<string, number>();
    for (const key of componentSamples.keys()) {
      result.set(key, 0);
    }
    return result;
  }

  // Calculate component ES contributions
  const contributions = new Map<string, number>();

  for (const [component, samples] of componentSamples) {
    let componentTailSum = 0;
    for (const idx of tailIndices) {
      componentTailSum += samples[idx];
    }
    contributions.set(component, -componentTailSum / tailIndices.length);
  }

  return contributions;
}

/**
 * Inverse CDF (quantile function) of standard normal distribution.
 */
function inverseNormalCDF(p: number): number {
  if (p <= 0 || p >= 1) {
    throw new Error('Probability must be between 0 and 1');
  }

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

  let q: number;

  if (p < pLow) {
    q = Math.sqrt(-2 * Math.log(p));
    return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
           ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  } else if (p > pHigh) {
    q = Math.sqrt(-2 * Math.log(1 - p));
    return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
            ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  } else {
    q = p - 0.5;
    const r = q * q;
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
 * Calculates the ES backtest (Kupiec test) for model validation.
 * Tests whether the observed exceptions match the expected frequency.
 *
 * @param returns - Historical returns/P&L
 * @param esEstimates - Historical ES estimates (same length as returns)
 * @param confidence - Confidence level used for ES
 * @returns Test statistic and p-value
 */
export function esBacktestKupiec(
  returns: number[],
  esEstimates: number[],
  confidence: number
): { statistic: number; pValue: number; exceptions: number; expected: number } {
  if (returns.length !== esEstimates.length) {
    throw new Error('Returns and ES estimates must have same length');
  }

  const alpha = 1 - confidence;
  const n = returns.length;

  // Count exceptions (losses exceeding ES)
  let exceptions = 0;
  for (let i = 0; i < n; i++) {
    if (returns[i] < -esEstimates[i]) {
      exceptions++;
    }
  }

  const expected = n * alpha;

  // Kupiec likelihood ratio test
  if (exceptions === 0) {
    return { statistic: -2 * n * Math.log(1 - alpha), pValue: 1, exceptions, expected };
  }
  if (exceptions === n) {
    return { statistic: -2 * n * Math.log(alpha), pValue: 0, exceptions, expected };
  }

  const piHat = exceptions / n;
  const lr = -2 * (
    exceptions * Math.log(alpha / piHat) +
    (n - exceptions) * Math.log((1 - alpha) / (1 - piHat))
  );

  // Chi-square p-value with 1 degree of freedom (approximate)
  const pValue = 1 - chiSquareCDF(lr, 1);

  return { statistic: lr, pValue, exceptions, expected };
}

/**
 * Approximate chi-square CDF for 1 degree of freedom.
 * Uses the fact that sqrt(X^2(1)) ~ N(0,1) for two-tailed test.
 */
function chiSquareCDF(x: number, df: number): number {
  if (df !== 1) {
    // Simple approximation for df=1
    return 0.5;
  }
  // For df=1, sqrt(x) ~ N(0,1)
  const z = Math.sqrt(Math.max(0, x));
  return 2 * (normalCDF(z) - 0.5);
}

/**
 * Standard normal CDF approximation.
 */
function normalCDF(x: number): number {
  const t = 1 / (1 + 0.2316419 * Math.abs(x));
  const d = 0.39894228 * Math.exp(-x * x / 2);
  const prob = d * t * (0.31938153 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
  return x > 0 ? 1 - prob : prob;
}