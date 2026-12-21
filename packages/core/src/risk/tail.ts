/**
 * Tail Risk Metrics
 *
 * Implements advanced tail risk measures including:
 * - High quantiles (95%, 99%, 99.5%)
 * - Hill estimator for tail index
 * - Generalized Pareto Distribution (GPD) fitting
 * - Expected shortfall at multiple levels
 */

import type { TailRiskMetrics } from '../types';

/**
 * Configuration for tail risk analysis
 */
export interface TailRiskOptions {
  /** Confidence levels for quantile/ES calculation */
  confidenceLevels?: number[];
  /** Threshold for GPD fitting (quantile, e.g., 0.95) */
  gpdThreshold?: number;
  /** Minimum number of tail observations for GPD fitting */
  minTailObservations?: number;
  /** Method for tail index estimation */
  tailIndexMethod?: 'hill' | 'pickands' | 'moments';
}

/**
 * Result of tail risk analysis
 */
export interface TailRiskResult {
  /** High quantiles */
  quantiles: Map<number, number>;
  /** Expected shortfall at each confidence level */
  expectedShortfall: Map<number, number>;
  /** Maximum observed loss */
  maxLoss: number;
  /** Hill estimator tail index (positive = heavy tail) */
  hillTailIndex: number;
  /** Hill estimator standard error */
  hillStandardError: number;
  /** GPD fit parameters (if successful) */
  gpdFit?: GPDResult;
  /** Tail risk metrics compatible with RiskMetrics interface */
  metrics: TailRiskMetrics;
}

/**
 * Generalized Pareto Distribution fit result
 */
export interface GPDResult {
  /** Shape parameter (xi) - positive = heavy tail, negative = bounded tail */
  shape: number;
  /** Scale parameter (beta) */
  scale: number;
  /** Threshold used for fitting */
  threshold: number;
  /** Number of exceedances */
  exceedances: number;
  /** Standard errors */
  standardErrors: { shape: number; scale: number };
  /** Goodness-of-fit p-value (Anderson-Darling) */
  gofPValue: number;
  /** Whether fit is reliable */
  isReliable: boolean;
}

/**
 * TailRiskMetrics class for comprehensive tail risk analysis
 */
export class TailRiskMetricsCalculator {
  private samples: number[];
  private sortedSamples: number[];
  private n: number;

  constructor(samples: number[]) {
    if (samples.length === 0) {
      throw new Error('Cannot analyze empty sample array');
    }
    this.samples = [...samples];
    this.sortedSamples = [...samples].sort((a, b) => a - b);
    this.n = samples.length;
  }

  /**
   * Calculates quantile at given confidence level
   * Uses linear interpolation for more accurate estimates
   */
  quantile(confidence: number): number {
    if (confidence <= 0 || confidence >= 1) {
      throw new Error('Confidence must be between 0 and 1');
    }

    // For losses (left tail), we want the (1-confidence) quantile
    const alpha = 1 - confidence;
    const index = alpha * (this.n - 1);
    const lower = Math.floor(index);
    const upper = Math.ceil(index);
    const weight = index - lower;

    if (lower === upper) {
      return this.sortedSamples[lower];
    }

    return this.sortedSamples[lower] * (1 - weight) + this.sortedSamples[upper] * weight;
  }

  /**
   * Calculates Expected Shortfall (CVaR) at given confidence level
   */
  expectedShortfall(confidence: number): number {
    if (confidence <= 0 || confidence >= 1) {
      throw new Error('Confidence must be between 0 and 1');
    }

    const alpha = 1 - confidence;
    const k = Math.ceil(alpha * this.n);

    if (k === 0) {
      return -this.quantile(confidence);
    }

    const tailSum = this.sortedSamples.slice(0, k).reduce((a, b) => a + b, 0);
    return -tailSum / k;
  }

  /**
   * Calculates maximum loss (minimum sample value)
   */
  maxLoss(): number {
    return -this.sortedSamples[0];
  }

  /**
   * Calculates Hill estimator for tail index.
   * The tail index alpha characterizes the heaviness of the tail:
   * - alpha > 0: heavy tail (power law decay)
   * - alpha = 0: exponential tail
   * - alpha < 0: bounded tail
   *
   * Uses the standard Hill estimator with optimal k selection
   * via the bootstrap method.
   */
  hillEstimator(options: { k?: number; method?: 'standard' | 'bootstrap' } = {}): {
    tailIndex: number;
    standardError: number;
    optimalK: number;
    confidenceInterval: { lower: number; upper: number };
  } {
    const losses = this.sortedSamples.map(x => -x).sort((a, b) => b - a); // Sort descending (largest losses first)
    const n = losses.length;

    // Determine k (number of upper order statistics to use)
    let k = options.k ?? this.selectOptimalK(losses);

    // Ensure k is reasonable
    k = Math.max(2, Math.min(k, Math.floor(n * 0.1), n - 1));

    // Standard Hill estimator
    let sumLogs = 0;
    for (let i = 0; i < k; i++) {
      sumLogs += Math.log(losses[i] / losses[k]);
    }
    const hillAlpha = sumLogs / k;

    // Standard error
    const hillSE = hillAlpha / Math.sqrt(k);

    // Asymptotic confidence interval (assuming normality of Hill estimator)
    const z = 1.96; // 95% CI
    const ciLower = hillAlpha - z * hillSE;
    const ciUpper = hillAlpha + z * hillSE;

    return {
      tailIndex: hillAlpha,
      standardError: hillSE,
      optimalK: k,
      confidenceInterval: { lower: ciLower, upper: ciUpper },
    };
  }

  /**
   * Selects optimal k for Hill estimator using bootstrap method
   * (simplified - uses fixed fraction for practicality)
   */
  private selectOptimalK(losses: number[]): number {
    const n = losses.length;
    // Rule of thumb: k ~ n^0.5 or n^0.667
    // Use n^0.667 as a reasonable default
    return Math.max(10, Math.floor(Math.pow(n, 2 / 3)));
  }

  /**
   * Fits Generalized Pareto Distribution to tail exceedances
   * using Maximum Likelihood Estimation (MLE)
   */
  fitGPD(thresholdQuantile: number = 0.95): GPDResult | null {
    const threshold = this.quantile(thresholdQuantile);

    // Get exceedances (losses beyond threshold)
    const exceedances = this.sortedSamples
      .filter(x => x < threshold)
      .map(x => threshold - x); // Convert to positive excesses

    if (exceedances.length < 20) {
      return null; // Not enough data for reliable fit
    }

    // MLE for GPD parameters
    const { shape, scale } = this.gpdMLE(exceedances);

    // Standard errors via observed Fisher information
    const standardErrors = this.gpdStandardErrors(exceedances, shape, scale);

    // Goodness-of-fit test (Anderson-Darling)
    const gofPValue = this.andersonDarlingTest(exceedances, shape, scale, threshold);

    return {
      shape,
      scale,
      threshold,
      exceedances: exceedances.length,
      standardErrors,
      gofPValue,
      isReliable: gofPValue > 0.05 && exceedances.length >= 50,
    };
  }

  /**
   * MLE for GPD parameters (shape xi, scale beta)
   */
  private gpdMLE(exceedances: number[]): { shape: number; scale: number } {
    const n = exceedances.length;
    const mean = exceedances.reduce((a, b) => a + b, 0) / n;

    // Method of moments starting values
    const variance = exceedances.reduce((sum, x) => sum + (x - mean) ** 2, 0) / n;
    let xi = 0.5 * (1 - mean ** 2 / variance);
    let beta = 0.5 * mean * (1 + mean ** 2 / variance);

    // Ensure valid starting values
    if (!isFinite(xi) || !isFinite(beta) || beta <= 0) {
      xi = 0.1;
      beta = mean;
    }

    // Fisher scoring optimization for GPD log-likelihood:
    //   l(xi, beta) = -n ln(beta) - (1 + 1/xi) sum ln(1 + xi * y_i / beta)
    // Expected Fisher info (SPD for xi > -0.5):
    //   I_11 = 2n / ((1 + xi)(1 + 2xi)), I_12 = n / (beta(1 + xi)(1 + 2xi)), I_22 = n / (beta^2 (1 + 2xi))
    xi = Math.max(-0.45, Math.min(2.0, xi));
    for (let iter = 0; iter < 100; iter++) {
      let s1 = 0;
      let s2 = 0;
      let invalid = false;

      for (const y of exceedances) {
        const z = (xi * y) / beta;
        const ratio = 1 + z;
        if (ratio <= 1e-12) {
          invalid = true;
          break;
        }
        const invRatio = 1 / ratio;
        if (Math.abs(xi) < 1e-6) {
          // Smooth limit as xi -> 0 (exponential tail)
          const yb = y / beta;
          s1 += 0.5 * yb * yb - yb;
          s2 += (yb - 1) / beta;
        } else {
          const logRatio = Math.log(ratio);
          s1 += logRatio / (xi * xi) - (1 + 1 / xi) * (y / beta) * invRatio;
          s2 += -1 / beta + (1 + xi) * (y / (beta * beta)) * invRatio;
        }
      }

      if (invalid) {
        xi = Math.max(-0.45, xi + 0.05);
        beta *= 1.1;
        continue;
      }

      const denom = (1 + xi) * (1 + 2 * xi);
      const i11 = (2 * n) / denom;
      const i12 = n / (beta * denom);
      const i22 = n / (beta * beta * (1 + 2 * xi));
      const det = i11 * i22 - i12 * i12;
      if (Math.abs(det) < 1e-18 || !isFinite(det)) break;

      const gpdLogLik = (cXi: number, cBeta: number): number => {
        if (cBeta <= 1e-12) return -Infinity;
        let ll = -n * Math.log(cBeta);
        if (Math.abs(cXi) < 1e-6) {
          for (const y of exceedances) ll -= y / cBeta;
        } else {
          const factor = 1 + 1 / cXi;
          for (const y of exceedances) {
            const ratio = 1 + (cXi * y) / cBeta;
            if (ratio <= 1e-12) return -Infinity;
            ll -= factor * Math.log(ratio);
          }
        }
        return ll;
      };

      const curLl = gpdLogLik(xi, beta);

      // Fisher scoring step: delta = I^{-1} * score (backtrack until valid AND ll increases)
      const deltaXi = (i22 * s1 - i12 * s2) / det;
      const deltaBeta = (-i12 * s1 + i11 * s2) / det;

      let step = 1.0;
      let accepted = false;
      for (let ls = 0; ls < 24; ls++) {
        const candXi = Math.max(-0.45, Math.min(5.0, xi + step * deltaXi));
        const candBeta = beta + step * deltaBeta;
        if (candBeta > 1e-12) {
          const candLl = gpdLogLik(candXi, candBeta);
          if (candLl > curLl - 1e-12) {
            xi = candXi;
            beta = candBeta;
            accepted = true;
            break;
          }
        }
        step *= 0.5;
      }

      if (!accepted || (Math.abs(step * deltaXi) < 1e-7 && Math.abs(step * deltaBeta) < 1e-7)) {
        break;
      }
    }

    return { shape: xi, scale: beta };
  }

  /**
   * Standard errors for GPD parameters
   */
  private gpdStandardErrors(
    exceedances: number[],
    xi: number,
    beta: number
  ): { shape: number; scale: number } {
    const n = exceedances.length;

    // Expected Fisher information matrix
    let i11 = 0, i12 = 0, i22 = 0;

    for (const y of exceedances) {
      const ratio = 1 + xi * y / beta;
      if (ratio <= 0) continue;

      const invRatio = 1 / ratio;

      i11 += (1 / (xi * xi)) * (1 - invRatio) ** 2;
      i12 += -(y / (beta * beta)) * invRatio * (1 + 1 / xi) * (1 - invRatio);
      i22 += (1 / (beta * beta)) * (1 - 2 * (1 + 1 / xi) * (y / beta) * invRatio + (1 + 1 / xi) * (1 + 2 / xi) * (y * y / (beta * beta)) * invRatio * invRatio);
    }

    // Invert information matrix
    const det = i11 * i22 - i12 * i12;
    if (det <= 0) {
      return { shape: Math.abs(xi) / Math.sqrt(n), scale: beta / Math.sqrt(n) };
    }

    const varXi = i22 / det;
    const varBeta = i11 / det;

    return {
      shape: Math.sqrt(Math.max(0, varXi)),
      scale: Math.sqrt(Math.max(0, varBeta)),
    };
  }

  /**
   * Anderson-Darling goodness-of-fit test for GPD
   */
  private andersonDarlingTest(
    exceedances: number[],
    xi: number,
    beta: number,
    threshold: number
  ): number {
    const n = exceedances.length;
    const sorted = [...exceedances].sort((a, b) => a - b);

    let adStat = -n;
    for (let i = 0; i < n; i++) {
      const y = sorted[i];
      const ratio = 1 + xi * y / beta;
      if (ratio <= 0) return 0;

      const cdf = 1 - Math.pow(ratio, -1 / xi);
      const cdfClamped = Math.max(1e-10, Math.min(1 - 1e-10, cdf));

      adStat -= (2 * i + 1) / n * (Math.log(cdfClamped) + Math.log(1 - cdfClamped));
    }

    // Approximate p-value for AD test (simplified)
    // For GPD, critical values differ - this is a rough approximation
    const adAdj = adStat * (1 + 0.75 / n + 2.25 / (n * n));
    return Math.exp(-1.2337 * adAdj); // Rough approximation
  }

  /**
   * Calculates VaR and ES using fitted GPD (extrapolation beyond sample)
   */
  gpdVaRES(confidence: number, gpdFit: GPDResult): { var: number; es: number } | null {
    if (!gpdFit || !gpdFit.isReliable) return null;

    const { shape, scale, threshold, exceedances } = gpdFit;
    const n = this.n;
    const nu = exceedances / n; // Rate of exceedances

    const alpha = 1 - confidence;
    if (alpha >= nu) {
      // Confidence level not in tail region covered by GPD
      return null;
    }

    // GPD quantile function
    const varGPD = threshold + (scale / shape) * (Math.pow(alpha / nu, -shape) - 1);

    // GPD expected shortfall
    let esGPD: number;
    if (shape < 1) {
      esGPD = (varGPD + scale - shape * threshold) / (1 - shape);
    } else {
      // Infinite mean for shape >= 1
      esGPD = Infinity;
    }

    return {
      var: -varGPD,
      es: -esGPD,
    };
  }

  /**
   * Comprehensive tail risk analysis
   */
  analyze(options: TailRiskOptions = {}): TailRiskResult {
    const confidenceLevels = options.confidenceLevels ?? [0.95, 0.99, 0.995];

    const quantiles = new Map<number, number>();
    const expectedShortfall = new Map<number, number>();

    for (const cl of confidenceLevels) {
      quantiles.set(cl, this.quantile(cl));
      expectedShortfall.set(cl, this.expectedShortfall(cl));
    }

    const maxLoss = this.maxLoss();
    const hill = this.hillEstimator();
    const gpdFit = this.fitGPD(options.gpdThreshold ?? 0.95);

    // Build TailRiskMetrics compatible with types
    const metrics: TailRiskMetrics = {
      quantile95: quantiles.get(0.95) ?? 0,
      quantile99: quantiles.get(0.99) ?? 0,
      quantile995: quantiles.get(0.995) ?? 0,
      maxLoss,
      expectedShortfall95: expectedShortfall.get(0.95) ?? 0,
      expectedShortfall99: expectedShortfall.get(0.99) ?? 0,
    };

    return {
      quantiles,
      expectedShortfall,
      maxLoss,
      hillTailIndex: hill.tailIndex,
      hillStandardError: hill.standardError,
      gpdFit: gpdFit ?? undefined,
      metrics,
    };
  }

  /**
   * Backtest tail risk model using Kupiec and Christoffersen tests
   */
  backtest(
    varEstimates: number[],
    confidence: number
  ): { kupiec: { stat: number; pValue: number }; christoffersen: { stat: number; pValue: number } } {
    if (varEstimates.length !== this.n) {
      throw new Error('VaR estimates must have same length as samples');
    }

    const alpha = 1 - confidence;
    const exceptions = this.samples.map((s, i) => s < -varEstimates[i] ? 1 : 0);
    const nExc = exceptions.reduce((a: number, b: number) => a + b, 0);

    // Kupiec test (unconditional coverage)
    let kupiecStat = 0;
    let kupiecP = 1;
    if (nExc > 0 && nExc < this.n) {
      const pi = nExc / this.n;
      kupiecStat = -2 * (nExc * Math.log(alpha / pi) + (this.n - nExc) * Math.log((1 - alpha) / (1 - pi)));
      kupiecP = 1 - this.chiSquareCDF(kupiecStat, 1);
    }

    // Christoffersen test (independence)
    let n00 = 0, n01 = 0, n10 = 0, n11 = 0;
    for (let i = 1; i < this.n; i++) {
      if (exceptions[i - 1] === 0 && exceptions[i] === 0) n00++;
      else if (exceptions[i - 1] === 0 && exceptions[i] === 1) n01++;
      else if (exceptions[i - 1] === 1 && exceptions[i] === 0) n10++;
      else n11++;
    }

    let christoffersenStat = 0;
    let christoffersenP = 1;
    if (n01 + n11 > 0 && n00 + n10 > 0) {
      const pi01 = n01 / (n00 + n01);
      const pi11 = n11 / (n10 + n11);
      const pi = (n01 + n11) / (n00 + n01 + n10 + n11);

      const lrInd = -2 * (
        n01 * Math.log(pi / pi01) + n00 * Math.log((1 - pi) / (1 - pi01)) +
        n11 * Math.log(pi / pi11) + n10 * Math.log((1 - pi) / (1 - pi11))
      );

      const lrCond = -2 * (
        n01 * Math.log(pi01 / pi) + n00 * Math.log((1 - pi01) / (1 - pi)) +
        n11 * Math.log(pi11 / pi) + n10 * Math.log((1 - pi11) / (1 - pi))
      );

      christoffersenStat = lrInd + lrCond;
      christoffersenP = 1 - this.chiSquareCDF(christoffersenStat, 2);
    }

    return {
      kupiec: { stat: kupiecStat, pValue: kupiecP },
      christoffersen: { stat: christoffersenStat, pValue: christoffersenP },
    };
  }

  private chiSquareCDF(x: number, df: number): number {
    if (df === 1) {
      const z = Math.sqrt(Math.max(0, x));
      return 2 * (this.normalCDF(z) - 0.5);
    } else if (df === 2) {
      return 1 - Math.exp(-x / 2);
    }
    // Simple approximation for other df
    return 0.5;
  }

  private normalCDF(x: number): number {
    const t = 1 / (1 + 0.2316419 * Math.abs(x));
    const d = 0.39894228 * Math.exp(-x * x / 2);
    const prob = d * t * (0.31938153 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    return x > 0 ? 1 - prob : prob;
  }
}

/**
 * Standalone functions for convenience
 */

export function calculateQuantile(samples: number[], confidence: number): number {
  const calc = new TailRiskMetricsCalculator(samples);
  return calc.quantile(confidence);
}

export function calculateExpectedShortfall(samples: number[], confidence: number): number {
  const calc = new TailRiskMetricsCalculator(samples);
  return calc.expectedShortfall(confidence);
}

export function calculateMaxLoss(samples: number[]): number {
  const calc = new TailRiskMetricsCalculator(samples);
  return calc.maxLoss();
}

export function calculateHillEstimator(samples: number[]): { tailIndex: number; standardError: number } {
  const calc = new TailRiskMetricsCalculator(samples);
  const result = calc.hillEstimator();
  return { tailIndex: result.tailIndex, standardError: result.standardError };
}

export function fitGPD(samples: number[], thresholdQuantile: number = 0.95): GPDResult | null {
  const calc = new TailRiskMetricsCalculator(samples);
  return calc.fitGPD(thresholdQuantile);
}

export function calculateTailRiskMetrics(samples: number[]): TailRiskMetrics {
  const calc = new TailRiskMetricsCalculator(samples);
  return calc.analyze().metrics;
}