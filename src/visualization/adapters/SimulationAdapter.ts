/**
 * Simulation Adapter - Quanteon Visualization Library
 *
 * Adapts SimulationResult to various statistical chart data formats.
 * Following dataviz methodology: data transforms are explicit, validated.
 */

import {
  SimulationResult,
  HistogramData,
  DensityData,
  BoxPlotData,
  ViolinData,
  RidgeData,
  QQPlotData,
  PPPlotData,
  ECDFData,
  ScatterMatrixData,
  ConvergenceData,
  DescriptiveStatistics
} from '../types/chart';

/**
 * Kernel density estimation (Gaussian kernel)
 */
function kernelDensityEstimate(
  data: number[],
  bandwidth: number,
  points: number = 500
): DensityData {
  const min = Math.min(...data);
  const max = Math.max(...data);
  const range = max - min;
  const x: number[] = [];
  const y: number[] = [];

  for (let i = 0; i < points; i++) {
    const xi = min - 0.5 * bandwidth + (i / (points - 1)) * (range + bandwidth);
    let density = 0;

    for (const d of data) {
      const u = (xi - d) / bandwidth;
      density += Math.exp(-0.5 * u * u) / Math.sqrt(2 * Math.PI);
    }

    x.push(xi);
    y.push(density / (data.length * bandwidth));
  }

  return { x, y };
}

/**
 * Calculate ECDF
 */
function calculateECDF(data: number[]): ECDFData {
  const sorted = [...data].sort((a, b) => a - b);
  const n = sorted.length;
  const x: number[] = [];
  const y: number[] = [];

  for (let i = 0; i < n; i++) {
    x.push(sorted[i]);
    y.push((i + 1) / n);
  }

  return { x, y };
}

/**
 * Calculate box plot statistics
 */
function calculateBoxPlotStats(data: number[]): {
  min: number;
  q1: number;
  median: number;
  q3: number;
  max: number;
  outliers: number[];
  whiskerLow: number;
  whiskerHigh: number;
} {
  const sorted = [...data].sort((a, b) => a - b);
  const n = sorted.length;

  const getPercentile = (p: number) => {
    const idx = p * (n - 1);
    const lower = Math.floor(idx);
    const upper = Math.ceil(idx);
    if (lower === upper) return sorted[lower];
    return sorted[lower] + (sorted[upper] - sorted[lower]) * (idx - lower);
  };

  const q1 = getPercentile(0.25);
  const median = getPercentile(0.5);
  const q3 = getPercentile(0.75);
  const iqr = q3 - q1;
  const whiskerLow = q1 - 1.5 * iqr;
  const whiskerHigh = q3 + 1.5 * iqr;

  const outliers = sorted.filter(v => v < whiskerLow || v > whiskerHigh);
  const min = sorted[0];
  const max = sorted[n - 1];

  return { min, q1, median, q3, max, outliers, whiskerLow, whiskerHigh };
}

/**
 * Simplified violin plot data (kernel density mirrored)
 */
function calculateViolinData(
  data: number[],
  bandwidth?: number
): ViolinData {
  const stats = calculateBoxPlotStats(data);
  const bw = bandwidth ?? 1.06 * Math.sqrt(
    data.reduce((sum, v) => sum + Math.pow(v - data.reduce((a, b) => a + b, 0) / data.length, 2), 0) / data.length
  ) * Math.pow(data.length, -0.2);

  const density = kernelDensityEstimate(data, bw);
  const maxDensity = Math.max(...density.y);
  const normalizedDensity = density.y.map((d: number) => d / maxDensity);

  return {
    x: density.x,
    density: normalizedDensity,
    stats
  };
}

export class SimulationAdapter {
  /**
   * Convert simulation result variable to histogram data
   */
  toHistogram(result: SimulationResult, variable: string): HistogramData {
    return result.histograms[variable];
  }

  /**
   * Convert simulation result variable to density data
   */
  toDensity(result: SimulationResult, variable: string, bandwidth?: number): DensityData {
    const samples = result.variables[variable];
    if (!samples) throw new Error(`Variable ${variable} not found in simulation result`);

    const bw = bandwidth ?? this.estimateBandwidth(samples);
    return kernelDensityEstimate(samples, bw);
  }

  /**
   * Convert simulation result variables to box plot data
   */
  toBoxPlot(result: SimulationResult, variables: string[]): BoxPlotData[] {
    return variables.map(v => {
      const samples = result.variables[v];
      if (!samples) throw new Error(`Variable ${v} not found in simulation result`);

      const stats = calculateBoxPlotStats(samples);
      return {
        variable: v,
        min: stats.min,
        q1: stats.q1,
        median: stats.median,
        q3: stats.q3,
        max: stats.max,
        outliers: stats.outliers,
        whiskerLow: stats.whiskerLow,
        whiskerHigh: stats.whiskerHigh
      };
    });
  }

  /**
   * Convert simulation result variables to violin plot data
   */
  toViolin(result: SimulationResult, variables: string[], bandwidth?: number): ViolinData[] {
    return variables.map(v => {
      const samples = result.variables[v];
      if (!samples) throw new Error(`Variable ${v} not found in simulation result`);

      return calculateViolinData(samples, bandwidth);
    });
  }

  /**
   * Convert simulation result variables to ridge plot data
   */
  toRidge(result: SimulationResult, variables: string[]): RidgeData {
    const series = variables.map(v => {
      const samples = result.variables[v];
      if (!samples) throw new Error(`Variable ${v} not found in simulation result`);

      const density = kernelDensityEstimate(samples, this.estimateBandwidth(samples));
      const maxDensity = Math.max(...density.y);
      const normalizedDensity = density.y.map((d: number) => d / maxDensity);

      return {
        variable: v,
        x: density.x,
        density: normalizedDensity,
        mean: samples.reduce((a, b) => a + b, 0) / samples.length
      };
    });

    return { series };
  }

  /**
   * Create Q-Q plot data against theoretical distribution
   */
  toQQPlot(
    result: SimulationResult,
    variable: string,
    theoreticalDist: string,
    theoreticalParams: Record<string, number> = {}
  ): QQPlotData {
    const samples = result.variables[variable];
    if (!samples) throw new Error(`Variable ${variable} not found in simulation result`);

    const sorted = [...samples].sort((a, b) => a - b);
    const n = sorted.length;

    // Standardize samples
    const mean = sorted.reduce((a, b) => a + b, 0) / n;
    const variance = sorted.reduce((sum, v) => sum + Math.pow(v - mean, 2), 0) / (n - 1);
    const std = Math.sqrt(variance) || 1;

    // Subsample for performance
    const numPoints = Math.min(n, 300);
    const step = n / numPoints;

    const theoretical: number[] = [];
    const sample: number[] = [];

    for (let i = 0; i < numPoints; i++) {
      const idx = Math.min(n - 1, Math.floor(i * step));
      const p = (idx + 1 - 0.375) / (n + 0.25); // Blom plotting position

      let theoreticalZ: number;
      if (theoreticalDist === 'normal') {
        theoreticalZ = normalQuantile(p);
      } else if (theoreticalDist === 'uniform') {
        theoreticalZ = p * 2 - 1;
      } else {
        theoreticalZ = -Math.log(1 - p); // Exponential
      }

      theoretical.push(theoreticalZ);
      sample.push((sorted[idx] - mean) / std);
    }

    return { theoretical, sample };
  }

  /**
   * Create P-P plot data
   */
  toPPPlot(
    result: SimulationResult,
    variable: string,
    theoreticalDist: string,
    theoreticalParams: Record<string, number> = {}
  ): PPPlotData {
    const samples = result.variables[variable];
    if (!samples) throw new Error(`Variable ${variable} not found in simulation result`);

    const sorted = [...samples].sort((a, b) => a - b);
    const n = sorted.length;

    // Empirical CDF
    const empirical: number[] = [];
    const theoretical: number[] = [];

    for (let i = 0; i < n; i++) {
      empirical.push((i + 1) / n);
      // For normal, use normal CDF of standardized value
      // This is simplified - production would use distribution-specific CDF
      const z = (sorted[i] - sorted.reduce((a, b) => a + b, 0) / n) /
        Math.sqrt(sorted.reduce((sum, v) => sum + Math.pow(v - sorted.reduce((a, b) => a + b, 0) / n, 2), 0) / (n - 1));
      theoretical.push(normalCDF(z));
    }

    return { theoretical, empirical };
  }

  /**
   * Create ECDF data
   */
  toECDF(result: SimulationResult, variable: string): ECDFData {
    const samples = result.variables[variable];
    if (!samples) throw new Error(`Variable ${variable} not found in simulation result`);

    return calculateECDF(samples);
  }

  /**
   * Create scatter matrix data
   */
  toScatterMatrix(result: SimulationResult, variables: string[]): ScatterMatrixData {
    const validVars = variables.filter(v => result.variables[v]);
    if (validVars.length === 0) throw new Error('No valid variables found');

    const n = result.variables[validVars[0]].length;
    const data: number[][] = validVars.map(v => result.variables[v]);
    const labels = validVars;

    // Calculate correlation matrix
    const correlations: number[][] = [];
    for (let i = 0; i < validVars.length; i++) {
      correlations[i] = [];
      for (let j = 0; j < validVars.length; j++) {
        if (i === j) {
          correlations[i][j] = 1;
        } else {
          const xi = data[i];
          const xj = data[j];
          const meanX = xi.reduce((a, b) => a + b, 0) / n;
          const meanY = xj.reduce((a, b) => a + b, 0) / n;
          let num = 0, denX = 0, denY = 0;
          for (let k = 0; k < n; k++) {
            const dx = xi[k] - meanX;
            const dy = xj[k] - meanY;
            num += dx * dy;
            denX += dx * dx;
            denY += dy * dy;
          }
          correlations[i][j] = denX > 0 && denY > 0 ? num / Math.sqrt(denX * denY) : 0;
        }
      }
    }

    return { data, labels, correlations };
  }

  /**
   * Get convergence data
   */
  toConvergence(result: SimulationResult): ConvergenceData {
    return result.convergence;
  }

  /**
   * Estimate optimal bandwidth using Silverman's rule
   */
  private estimateBandwidth(data: number[]): number {
    const n = data.length;
    if (n < 2) return 1;

    const mean = data.reduce((a, b) => a + b, 0) / n;
    const std = Math.sqrt(data.reduce((sum, v) => sum + Math.pow(v - mean, 2), 0) / (n - 1));
    const iqr = this.calculateIQR(data);

    // Silverman's rule: 0.9 * min(std, iqr/1.34) * n^(-1/5)
    return 0.9 * Math.min(std, iqr / 1.34) * Math.pow(n, -0.2);
  }

  private calculateIQR(data: number[]): number {
    const sorted = [...data].sort((a, b) => a - b);
    const n = sorted.length;
    const q1 = sorted[Math.floor(0.25 * n)];
    const q3 = sorted[Math.floor(0.75 * n)];
    return q3 - q1;
  }
}

// Helper functions
function normalQuantile(p: number): number {
  // Peter John Acklam's approximation
  const a = [-3.969683028665376e+01, 2.209460984245205e+02, -2.759285104469687e+02, 1.383577518672690e+02, -3.066479806614716e+01, 2.506628277459239e+00];
  const b = [-5.447609879822406e+01, 1.615858368580409e+02, -1.556989798598866e+02, 6.680131188771972e+01, -1.328068155288572e+01];
  const c = [-7.784894002430293e-03, -3.223964580411365e-01, -2.400758277161838e+00, -2.549732539343734e+00, 4.374664141464968e+00, 2.938163982698783e+00];
  const d = [7.784695709041462e-03, 3.224671290700398e-01, 2.445134137142996e+00, 3.754408661907416e+00];

  const plow = 0.02425;
  const phigh = 1 - plow;

  let q, r;

  if (p < plow) {
    q = Math.sqrt(-2 * Math.log(p));
    r = ((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5];
    r = r / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
    return r;
  } else if (p > phigh) {
    q = Math.sqrt(-2 * Math.log(1 - p));
    r = ((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5];
    r = r / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
    return -r;
  } else {
    q = p - 0.5;
    r = q * q;
    const num = ((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5];
    const den = ((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1;
    return q * num / den;
  }
}

function normalCDF(x: number): number {
  return 0.5 * (1 + erf(x / Math.sqrt(2)));
}

function erf(x: number): number {
  // Abramowitz and Stegun approximation
  const a1 = 0.254829592;
  const a2 = -0.284496736;
  const a3 = 1.421413741;
  const a4 = -1.453152027;
  const a5 = 1.061405429;
  const p = 0.3275911;

  const sign = x < 0 ? -1 : 1;
  x = Math.abs(x);

  const t = 1 / (1 + p * x);
  const y = 1 - ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * Math.exp(-x * x);

  return sign * y;
}