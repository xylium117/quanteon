/**
 * Numerically Stable Statistical Accumulator and Online Algorithms
 *
 * Implements:
 * - Welford's algorithm for online mean, variance, skewness, and kurtosis
 * - Running min, max, count
 * - Quantile estimation & percentiles
 * - Standard error and Student-t / Normal confidence intervals
 * - Histogram binning with Freedman-Diaconis rule
 */

import type { DescriptiveStatistics, HistogramData, ConvergenceData } from '../types';
import { normalQuantile } from '../distributions/mathUtils';
import { simdWelfordBatch, simdMin, simdMax } from '../simd';

export class StatisticalAccumulator {
  private n: number = 0;
  private m1: number = 0; // Mean
  private m2: number = 0; // Sum of squared differences from mean (M2)
  private m3: number = 0; // M3 for skewness
  private m4: number = 0; // M4 for kurtosis
  private minVal: number = Infinity;
  private maxVal: number = -Infinity;

  // Track running convergence points
  private runningIterations: number[] = [];
  private runningMeans: number[] = [];
  private runningStds: number[] = [];
  private confLowers: number[] = [];
  private confUppers: number[] = [];

  // Reservoir / sample buffer for percentiles and histogram
  // If samples are kept, capped to e.g. 50,000 for browser memory efficiency
  private samples: number[] = [];
  private maxStoredSamples: number = 50000;

  constructor(maxStoredSamples: number = 50000) {
    this.maxStoredSamples = maxStoredSamples;
  }

  /**
   * Resets accumulator to zero state
   */
  public reset(): void {
    this.n = 0;
    this.m1 = 0;
    this.m2 = 0;
    this.m3 = 0;
    this.m4 = 0;
    this.minVal = Infinity;
    this.maxVal = -Infinity;
    this.runningIterations = [];
    this.runningMeans = [];
    this.runningStds = [];
    this.confLowers = [];
    this.confUppers = [];
    this.samples = [];
  }

  /**
   * Pushes a single observation using Terriberry / Welford online update
   */
  private rngState: number = 0x9e3779b9;

  private nextRandom(): number {
    let t = (this.rngState = (this.rngState + 0x6d2b79f5) | 0);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  public push(x: number): void {
    if (isNaN(x) || !isFinite(x)) return;

    const n1 = this.n;
    this.n++;
    const delta = x - this.m1;
    const delta_n = delta / this.n;
    const delta_n2 = delta_n * delta_n;
    const term1 = delta * delta_n * n1;

    this.m1 += delta_n;
    this.m4 += term1 * delta_n2 * (this.n * this.n - 3 * this.n + 3) +
               6 * delta_n2 * this.m2 - 4 * delta_n * this.m3;
    this.m3 += term1 * delta_n * (this.n - 2) - 3 * delta_n * this.m2;
    this.m2 += term1;

    if (x < this.minVal) this.minVal = x;
    if (x > this.maxVal) this.maxVal = x;

    // Buffer sample for quantile estimation
    if (this.samples.length < this.maxStoredSamples) {
      this.samples.push(x);
    } else {
      // Deterministic reservoir sampling (Algorithm R) — avoids global Math.random()
      const j = Math.floor(this.nextRandom() * this.n);
      if (j < this.maxStoredSamples) {
        this.samples[j] = x;
      }
    }
  }

  /**
   * Pushes a batch of numbers - SIMD accelerated
   */
  public pushBatch(values: ArrayLike<number>): void {
    const len = values.length;
    if (len === 0) return;

    // Convert to Float64Array for SIMD operations
    const arr = values instanceof Float64Array ? values : new Float64Array(values);

    // SIMD batch Welford update
    const res = simdWelfordBatch(this.m1, this.m2, this.m3, this.m4, arr, this.n);
    this.m1 = res.mean;
    this.m2 = res.m2;
    this.m3 = res.m3;
    this.m4 = res.m4;
    this.n = res.n;

    // Update min/max using SIMD reduction
    const batchMin = simdMin(arr);
    const batchMax = simdMax(arr);
    if (batchMin < this.minVal) this.minVal = batchMin;
    if (batchMax > this.maxVal) this.maxVal = batchMax;

    // Buffer samples for quantile estimation (Algorithm R with per-element running count, D3)
    const prevCount = this.n - len;
    for (let i = 0; i < len; i++) {
      const x = arr[i];
      if (this.samples.length < this.maxStoredSamples) {
        this.samples.push(x);
      } else {
        const runningN = prevCount + i + 1;
        const j = Math.floor(this.nextRandom() * runningN);
        if (j < this.maxStoredSamples) {
          this.samples[j] = x;
        }
      }
    }
  }

  /**
   * Records a snapshot of convergence at current iteration
   */
  public recordConvergenceSnapshot(confidenceLevel: number = 0.95, theoreticalMean?: number): void {
    if (this.n < 2) return;
    const mean = this.m1;
    const variance = this.m2 / (this.n - 1);
    const std = Math.sqrt(Math.max(0, variance));
    const se = std / Math.sqrt(this.n);
    const z = normalQuantile(1 - (1 - confidenceLevel) / 2);

    this.runningIterations.push(this.n);
    this.runningMeans.push(mean);
    this.runningStds.push(std);
    this.confLowers.push(mean - z * se);
    this.confUppers.push(mean + z * se);
  }

  public getCount(): number {
    return this.n;
  }

  public getMean(): number {
    return this.n > 0 ? this.m1 : 0;
  }

  public getVariance(): number {
    return this.n > 1 ? this.m2 / (this.n - 1) : 0;
  }

  public getStandardDeviation(): number {
    return Math.sqrt(this.getVariance());
  }

  public getStandardError(): number {
    return this.n > 0 ? this.getStandardDeviation() / Math.sqrt(this.n) : 0;
  }

  public getSkewness(): number {
    if (this.n < 3) return 0;
    const variance = this.m2 / (this.n - 1);
    if (variance === 0) return 0;
    const s = Math.sqrt(variance);
    // Adjusted Fisher-Pearson standardized moment coefficient
    return (Math.sqrt(this.n * (this.n - 1)) / (this.n - 2)) * (this.m3 / Math.pow(this.m2, 1.5)) * Math.sqrt(this.n);
  }

  public getKurtosis(): number {
    if (this.n < 4) return 0;
    const variance = this.m2 / (this.n - 1);
    if (variance === 0) return 0;
    // Unbiased sample excess kurtosis (Joanes & Gill G2, 0 for normal)
    const m2Sq = this.m2 * this.m2;
    const term =
      ((this.n - 1) * this.n * (this.n + 1) * this.m4) / m2Sq -
      3 * (this.n - 1) * (this.n - 1);
    return term / ((this.n - 2) * (this.n - 3));
  }

  public getStoredSamples(): number[] {
    return this.samples;
  }

  /**
   * Computes comprehensive descriptive statistics
   */
  public computeDescriptiveStatistics(confidenceLevel: number = 0.95): DescriptiveStatistics {
    const count = this.n;
    const mean = this.getMean();
    const variance = this.getVariance();
    const standardDeviation = Math.sqrt(variance);
    const standardError = count > 0 ? standardDeviation / Math.sqrt(count) : 0;

    // Sort stored samples for percentiles
    const sorted = [...this.samples].sort((a, b) => a - b);
    const nSamples = sorted.length;

    const getQuantile = (q: number): number => {
      if (nSamples === 0) return 0;
      if (nSamples === 1) return sorted[0];
      const pos = q * (nSamples - 1);
      const base = Math.floor(pos);
      const rest = pos - base;
      if (base + 1 < nSamples) {
        return sorted[base] + rest * (sorted[base + 1] - sorted[base]);
      }
      return sorted[base];
    };

    const median = getQuantile(0.5);
    const q1 = getQuantile(0.25);
    const q3 = getQuantile(0.75);
    const iqr = q3 - q1;

    const percentiles: Record<number, number> = {
      1: getQuantile(0.01),
      5: getQuantile(0.05),
      10: getQuantile(0.10),
      25: q1,
      50: median,
      75: q3,
      90: getQuantile(0.90),
      95: getQuantile(0.95),
      99: getQuantile(0.99),
      99.9: getQuantile(0.999),
    };

    // Confidence interval via critical z-value
    const alpha = 1 - confidenceLevel;
    const z = normalQuantile(1 - alpha / 2);
    const marginOfError = z * standardError;

    return {
      count,
      mean,
      median,
      variance,
      standardDeviation,
      standardError,
      min: count > 0 ? this.minVal : 0,
      max: count > 0 ? this.maxVal : 0,
      q1,
      q3,
      iqr,
      skewness: this.getSkewness(),
      kurtosis: this.getKurtosis(),
      confidenceInterval: {
        lower: mean - marginOfError,
        upper: mean + marginOfError,
        level: confidenceLevel,
      },
      percentiles,
    };
  }

  /**
   * Generates histogram data
   */
  public computeHistogram(requestedBins?: number): HistogramData {
    const samples = this.samples;
    const n = samples.length;
    if (n === 0) {
      return { bins: [], counts: [], density: [], binWidth: 0, binEdges: [] };
    }

    // For discrete / binary outputs with few unique values (e.g. {0, 4} in Pi estimation),
    // bin directly at the exact observed values instead of continuous midpoints like 0.12 / 3.88.
    if (!requestedBins) {
      const freq = new Map<number, number>();
      let discrete = true;
      for (let i = 0; i < n; i++) {
        const v = samples[i]!;
        freq.set(v, (freq.get(v) ?? 0) + 1);
        if (freq.size > 12) {
          discrete = false;
          break;
        }
      }
      if (discrete && freq.size > 0) {
        const uniqueVals = Array.from(freq.keys()).sort((a, b) => a - b);
        const counts = uniqueVals.map((v) => freq.get(v) ?? 0);
        const density = counts.map((c) => c / n);
        const binWidth =
          uniqueVals.length > 1
            ? (uniqueVals[uniqueVals.length - 1]! - uniqueVals[0]!) /
              (uniqueVals.length - 1)
            : 1;
        const binEdges = [
          ...uniqueVals.map((v) => v - binWidth / 2),
          uniqueVals[uniqueVals.length - 1]! + binWidth / 2,
        ];
        return { bins: uniqueVals, counts, density, binWidth, binEdges };
      }
    }

    let min = this.minVal;
    let max = this.maxVal;

    // Handle single-value edge case
    if (min === max) {
      min -= 0.5;
      max += 0.5;
    }

    // Determine bin count: Freedman-Diaconis rule: h = 2 * IQR * n^(-1/3)
    let numBins = requestedBins;
    if (!numBins || numBins <= 0) {
      const sorted = [...samples].sort((a, b) => a - b);
      const q1 = sorted[Math.floor(0.25 * n)];
      const q3 = sorted[Math.floor(0.75 * n)];
      const iqr = q3 - q1;

      if (iqr > 0) {
        const binWidth = (2 * iqr) / Math.cbrt(n);
        numBins = Math.round((max - min) / binWidth);
      } else {
        // Sturges rule fallback
        numBins = Math.round(1 + 3.322 * Math.log10(n));
      }
      numBins = Math.max(10, Math.min(80, numBins));
    }

    const binWidth = (max - min) / numBins;
    const counts = new Array(numBins).fill(0);
    const binEdges = new Array(numBins + 1);
    const bins = new Array(numBins);

    for (let i = 0; i <= numBins; i++) {
      binEdges[i] = min + i * binWidth;
    }
    for (let i = 0; i < numBins; i++) {
      bins[i] = min + (i + 0.5) * binWidth;
    }

    for (let i = 0; i < n; i++) {
      const val = samples[i];
      let binIdx = Math.floor((val - min) / binWidth);
      if (binIdx >= numBins) binIdx = numBins - 1;
      if (binIdx < 0) binIdx = 0;
      counts[binIdx]++;
    }

    const density = counts.map((c) => (c / (n * binWidth)));

    return {
      bins,
      counts,
      density,
      binWidth,
      binEdges,
    };
  }

  /**
   * Retrieves convergence data
   */
  public getConvergenceData(theoreticalMean?: number): ConvergenceData {
    return {
      iteration: [...this.runningIterations],
      runningMean: [...this.runningMeans],
      runningStd: [...this.runningStds],
      confidenceLower: [...this.confLowers],
      confidenceUpper: [...this.confUppers],
      theoreticalMean,
    };
  }
}
