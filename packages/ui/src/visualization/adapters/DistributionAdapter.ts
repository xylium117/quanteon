/**
 * Distribution Adapter - Quanteon Visualization Library
 *
 * Adapts core Distribution types to statistical chart data formats.
 * Following dataviz methodology: data transforms are explicit, not magical.
 */

import {
  DistributionDefinition,
  HistogramData,
  DensityData,
  QuantileData,
  CDFData,
  DistributionType
} from '../types/chart';
import { normalQuantile } from '../../distributions/mathUtils';

function getDistributionParams(dist: DistributionDefinition): Record<string, number> {
  if (Array.isArray(dist.parameters)) {
    return Object.fromEntries(dist.parameters.map((p) => [p.name, p.default ?? 0]));
  }
  return dist.parameters as unknown as Record<string, number>;
}

/**
 * Creates histogram data from a distribution by sampling
 */
export function distributionToHistogram(
  dist: DistributionDefinition,
  samples: number = 10000,
  rng: () => number = Math.random
): HistogramData {
  // Generate samples
  const params = getDistributionParams(dist);
  const values: number[] = [];
  for (let i = 0; i < samples; i++) {
    values.push(dist.sample(params, rng));
  }

  // Compute histogram using Freedman-Diaconis rule
  const sorted = values.sort((a, b) => a - b);
  const n = sorted.length;
  const iqr = sorted[Math.floor(0.75 * n)] - sorted[Math.floor(0.25 * n)];
  const binWidth = 2 * iqr / Math.cbrt(n);
  const range = sorted[n - 1] - sorted[0];
  const numBins = Math.max(10, Math.ceil(range / binWidth));

  const binEdges: number[] = [];
  const binWidthActual = range / numBins;
  for (let i = 0; i <= numBins; i++) {
    binEdges.push(sorted[0] + i * binWidthActual);
  }

  const bins: number[] = [];
  const counts: number[] = [];
  const density: number[] = [];

  for (let i = 0; i < numBins; i++) {
    const binStart = binEdges[i];
    const binEnd = binEdges[i + 1];
    const binCenter = (binStart + binEnd) / 2;

    let count = 0;
    for (const v of values) {
      if (v >= binStart && (v < binEnd || (i === numBins - 1 && v <= binEnd))) {
        count++;
      }
    }

    bins.push(binCenter);
    counts.push(count);
    density.push(count / (values.length * binWidthActual));
  }

  return {
    bins,
    counts,
    density,
    binWidth: binWidthActual,
    binEdges
  };
}

/**
 * Creates density data from a distribution PDF
 */
export function distributionToDensity(
  dist: DistributionDefinition,
  points: number = 500
): DensityData {
  const { min, max } = dist.support;
  const params = getDistributionParams(dist);
  const minVal = min === '-inf' ? dist.mean(params) - 5 * Math.sqrt(dist.variance(params)) : min;
  const maxVal = max === '+inf' ? dist.mean(params) + 5 * Math.sqrt(dist.variance(params)) : max;

  const x: number[] = [];
  const y: number[] = [];
  const step = (maxVal - minVal) / (points - 1);

  for (let i = 0; i < points; i++) {
    const xi = minVal + i * step;
    x.push(xi);
    y.push(dist.pdf(xi, params));
  }

  return { x, y };
}

/**
 * Creates quantile data from a distribution CDF inverse
 */
export function distributionToQuantiles(
  dist: DistributionDefinition,
  probs: number[]
): QuantileData {
  const params = getDistributionParams(dist);
  return probs.map(p => {
    // For distributions without explicit quantile function, use numerical inversion
    // This is a simplified implementation - production would use more robust methods
    const mean = dist.mean(params);
    const std = Math.sqrt(dist.variance(params));

    if (dist.type === 'normal') {
      return mean + std * normalQuantile(p);
    }

    // Fallback: use CDF numerical inversion (placeholder)
    return mean + std * normalQuantile(p);
  });
}

/**
 * Creates CDF data from a distribution
 */
export function distributionToCDF(
  dist: DistributionDefinition,
  points: number = 500
): CDFData {
  const { min, max } = dist.support;
  const params = getDistributionParams(dist);
  const mean = dist.mean(params);
  const std = Math.sqrt(dist.variance(params));
  const minVal = min === '-inf' ? mean - 5 * std : min;
  const maxVal = max === '+inf' ? mean + 5 * std : max;

  const x: number[] = [];
  const y: number[] = [];
  const step = (maxVal - minVal) / (points - 1);

  for (let i = 0; i < points; i++) {
    const xi = minVal + i * step;
    x.push(xi);
    y.push(dist.cdf(xi, params));
  }

  return { x, y };
}

/**
 * Creates theoretical quantile data for Q-Q plots
 */
export function distributionToTheoreticalQuantiles(
  dist: DistributionDefinition,
  sampleSize: number,
  probs: number[]
): number[] {
  const params = getDistributionParams(dist);
  return probs.map(p => {
    // Simplified: use normal quantile for all distributions as reference
    // Production would use distribution-specific quantile functions
    if (dist.type === 'normal') {
      const mean = dist.mean(params);
      const std = Math.sqrt(dist.variance(params));
      return mean + std * normalQuantile(p);
    }
    return normalQuantile(p);
  });
}