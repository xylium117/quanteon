/**
 * Variance Reduction Techniques for Monte Carlo Simulation
 *
 * Implements:
 * 1. Control Variates - using known analytical solutions as controls
 * 2. Importance Sampling with Cross-Entropy optimization
 * 3. Conditional Monte Carlo
 * 4. Stratified sampling with optimal allocation (Neyman)
 */

import type { SamplingStrategy, RandomVariable } from "../types";
import { createSeededRNG } from "../random/rng";

// Inline normal CDF and PDF to avoid import issues
function normalCDF(x: number): number {
  // Abramowitz and Stegun approximation for standard normal CDF
  const a1 = 0.254829592;
  const a2 = -0.284496736;
  const a3 = 1.421413741;
  const a4 = -1.453152027;
  const a5 = 1.061405429;
  const p = 0.3275911;

  const sign = x < 0 ? -1 : 1;
  const absX = Math.abs(x) / Math.sqrt(2);

  const t = 1 / (1 + p * absX);
  const y =
    1 -
    ((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * Math.exp(-absX * absX);

  return 0.5 * (1 + sign * y);
}

function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

// ============================================================================
// Control Variates
// ============================================================================

export interface ControlVariate {
  name: string;
  /** Evaluate the control variate for a given sample path */
  evaluate(sample: Float64Array, pathIndex: number, dims: number): number;
  /** Known analytical expectation of the control variate */
  expectation: number;
  /** Covariance between payoff and control (estimated during pilot run) */
  covariance?: number;
  /** Variance of control variate (estimated during pilot run) */
  variance?: number;
}

/**
 * Black-Scholes control variate for European options
 * Works when the payoff is a European call/put on a single asset following GBM
 */
export function createBlackScholesControlVariate(
  spot: number,
  strike: number,
  rate: number,
  volatility: number,
  timeToMaturity: number,
  isCall: boolean = true,
): ControlVariate {
  const d1 =
    (Math.log(spot / strike) +
      (rate + 0.5 * volatility * volatility) * timeToMaturity) /
    (volatility * Math.sqrt(timeToMaturity));
  const d2 = d1 - volatility * Math.sqrt(timeToMaturity);
  const expectation = isCall
    ? spot * normalCDF(d1) -
      strike * Math.exp(-rate * timeToMaturity) * normalCDF(d2)
    : strike * Math.exp(-rate * timeToMaturity) * normalCDF(-d2) -
      spot * normalCDF(-d1);

  return {
    name: "black-scholes-european",
    expectation,
    evaluate(sample: Float64Array, pathIndex: number, dims: number): number {
      // For 1D GBM: S_T = S_0 * exp((r - 0.5*σ²)*T + σ*sqrt(T)*Z)
      // Z is the first dimension of the sample
      const z = sample[pathIndex * dims];
      const sT =
        spot *
        Math.exp(
          (rate - 0.5 * volatility * volatility) * timeToMaturity +
            volatility * Math.sqrt(timeToMaturity) * z,
        );
      const payoff = isCall
        ? Math.max(sT - strike, 0)
        : Math.max(strike - sT, 0);
      return payoff * Math.exp(-rate * timeToMaturity);
    },
  };
}

/**
 * Generic control variate for linear payoffs
 * Useful when payoff is approximately linear in the underlying
 */
export function createLinearControlVariate(
  coefficients: number[], // Linear coefficients for each dimension
  intercept: number = 0,
): ControlVariate {
  return {
    name: "linear-control",
    expectation: intercept, // E[sum(c_i * U_i)] = sum(c_i * 0.5) for U~Uniform(0,1)
    evaluate(sample: Float64Array, pathIndex: number, dims: number): number {
      let sum = intercept;
      for (let d = 0; d < Math.min(coefficients.length, dims); d++) {
        sum += coefficients[d] * (sample[pathIndex * dims + d] - 0.5);
      }
      return sum;
    },
  };
}

/**
 * Control variate estimator with optimal coefficient (beta*)
 * Reduces variance by: Var(Y - β*(C - E[C])) = Var(Y) - Cov(Y,C)²/Var(C)
 */
export class ControlVariateEstimator {
  private controls: ControlVariate[] = [];
  private pilotRuns: number = 10000;
  private beta: number[] = [];

  constructor(controls: ControlVariate[] = [], pilotRuns: number = 10000) {
    this.controls = controls;
    this.pilotRuns = pilotRuns;
  }

  addControl(control: ControlVariate): void {
    this.controls.push(control);
  }

  /**
   * Estimate optimal beta coefficients using pilot runs
   */
  calibrate(
    payoffFn: (sample: Float64Array, pathIndex: number, dims: number) => number,
    samples: Float64Array,
    dims: number,
  ): void {
    const n = Math.min(this.pilotRuns, samples.length / dims);
    const controlValues: number[][] = this.controls.map(() => new Array(n));
    const payoffs: number[] = new Array(n);

    // Evaluate controls and payoffs on pilot samples
    for (let i = 0; i < n; i++) {
      payoffs[i] = payoffFn(samples, i, dims);
      for (let j = 0; j < this.controls.length; j++) {
        controlValues[j][i] = this.controls[j].evaluate(samples, i, dims);
      }
    }

    // Compute optimal beta for each control: β* = Cov(Y, C) / Var(C)
    this.beta = [];
    for (let j = 0; j < this.controls.length; j++) {
      const cVals = controlValues[j];
      const cMean = cVals.reduce((a, b) => a + b, 0) / n;
      const yMean = payoffs.reduce((a, b) => a + b, 0) / n;

      let cov = 0;
      let varC = 0;
      for (let i = 0; i < n; i++) {
        const dy = payoffs[i] - yMean;
        const dc = cVals[i] - cMean;
        cov += dy * dc;
        varC += dc * dc;
      }
      cov /= n;
      varC /= n;

      this.controls[j].covariance = cov;
      this.controls[j].variance = varC;
      this.beta[j] = varC > 0 ? cov / varC : 0;
    }
  }

  /**
   * Apply control variate correction to a payoff
   */
  adjust(
    payoff: number,
    sample: Float64Array,
    pathIndex: number,
    dims: number,
  ): number {
    let adjusted = payoff;
    for (let j = 0; j < this.controls.length; j++) {
      const cVal = this.controls[j].evaluate(sample, pathIndex, dims);
      adjusted -= this.beta[j] * (cVal - this.controls[j].expectation);
    }
    return adjusted;
  }

  /**
   * Get variance reduction factor estimate
   */
  getVarianceReduction(): number {
    if (this.controls.length === 0) return 1;
    let totalReduction = 1;
    for (let j = 0; j < this.controls.length; j++) {
      const rho2 =
        this.controls[j].covariance !== undefined &&
        this.controls[j].variance !== undefined
          ? this.controls[j].covariance! ** 2 /
            (this.controls[j].variance! * this.controls[j].variance!)
          : 0;
      totalReduction *= 1 - Math.min(rho2, 0.99); // Cap at 99% reduction per control
    }
    return 1 / totalReduction;
  }

  getBeta(): number[] {
    return [...this.beta];
  }
}

// ============================================================================
// Importance Sampling with Cross-Entropy Method
// ============================================================================

export interface ImportanceProposal {
  /** Number of dimensions */
  readonly dims: number;
  /** Sample from the proposal distribution */
  sample(rng: () => number, dims: number): Float64Array;
  /** Log-density of proposal distribution */
  logDensity(x: Float64Array): number;
  /** Log-density of target distribution */
  logTargetDensity(x: Float64Array): number;
  /** Update proposal parameters based on elite samples */
  update(eliteSamples: Float64Array[]): void;
}

/**
 * Gaussian mixture proposal for importance sampling
 * Cross-entropy method updates mixture parameters to minimize KL divergence
 */
export class GaussianMixtureProposal implements ImportanceProposal {
  readonly dims: number;
  private weights: number[];
  private means: number[][];
  private covs: number[][][];
  private components: number;

  constructor(dims: number, components: number = 3) {
    this.dims = dims;
    this.components = components;
    this.weights = new Array(components).fill(1 / components);
    this.means = Array.from({ length: components }, () =>
      Array.from({ length: dims }, () => Math.random() - 0.5),
    );
    this.covs = Array.from({ length: components }, () =>
      Array.from({ length: dims }, (_, i) =>
        Array.from({ length: dims }, (_, j) => (i === j ? 1.0 : 0.0)),
      ),
    );
  }

  sample(rng: () => number, _dims: number): Float64Array {
    // Select component by weights
    const u = rng();
    let cumWeight = 0;
    let comp = this.components - 1;
    for (let i = 0; i < this.components; i++) {
      cumWeight += this.weights[i];
      if (u < cumWeight) {
        comp = i;
        break;
      }
    }

    // Sample from selected Gaussian using Box-Muller
    const result = new Float64Array(this.dims);
    const mean = this.means[comp];
    const cov = this.covs[comp];

    // Cholesky decomposition of covariance
    const L = this.cholesky(cov);

    // Draw independent standard normal vector z ~ N(0, I_d), then compute mean + L * z
    const z = new Float64Array(this.dims);
    for (let i = 0; i < this.dims; i++) {
      const u1 = Math.max(rng(), 1e-15);
      const u2 = rng();
      z[i] = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
    }

    for (let i = 0; i < this.dims; i++) {
      let val = mean[i];
      for (let j = 0; j <= i; j++) {
        val += L[i][j] * z[j];
      }
      result[i] = val;
    }

    return result;
  }

  private cholesky(A: number[][]): number[][] {
    const n = A.length;
    const L = Array.from({ length: n }, () => new Array(n).fill(0));

    for (let i = 0; i < n; i++) {
      for (let j = 0; j <= i; j++) {
        let sum = 0;
        for (let k = 0; k < j; k++) {
          sum += L[i][k] * L[j][k];
        }
        if (i === j) {
          L[i][j] = Math.sqrt(Math.max(0, A[i][i] - sum));
        } else {
          L[i][j] = (A[i][j] - sum) / L[j][j];
        }
      }
    }
    return L;
  }

  logDensity(x: Float64Array): number {
    // Log-sum-exp of component densities
    let maxLog = -Infinity;
    const logProbs: number[] = [];

    for (let c = 0; c < this.components; c++) {
      let logProb = Math.log(this.weights[c]);
      const mean = this.means[c];
      const cov = this.covs[c];

      // Mahalanobis distance
      const diff = new Array(this.dims);
      for (let i = 0; i < this.dims; i++) diff[i] = x[i] - mean[i];

      // For diagonal cov, this is simple
      let mahal = 0;
      let logDet = 0;
      for (let i = 0; i < this.dims; i++) {
        const varI = Math.max(1e-10, cov[i][i]);
        mahal += (diff[i] * diff[i]) / varI;
        logDet += Math.log(varI);
      }

      logProb -= 0.5 * (this.dims * Math.log(2 * Math.PI) + logDet + mahal);
      logProbs.push(logProb);
      if (logProb > maxLog) maxLog = logProb;
    }

    // Log-sum-exp
    let sum = 0;
    for (const lp of logProbs) {
      sum += Math.exp(lp - maxLog);
    }
    return maxLog + Math.log(sum);
  }

  logTargetDensity(x: Float64Array): number {
    // Standard normal target
    let sum = 0;
    for (let i = 0; i < this.dims; i++) {
      sum += -0.5 * x[i] * x[i];
    }
    return sum - 0.5 * this.dims * Math.log(2 * Math.PI);
  }

  update(eliteSamples: Float64Array[]): void {
    if (eliteSamples.length === 0) return;

    const nElite = eliteSamples.length;

    // Update each component using EM-like step
    // Simplified: just update the first component to match elite samples
    const mean = new Array(this.dims).fill(0);
    const cov = Array.from({ length: this.dims }, () =>
      new Array(this.dims).fill(0),
    );

    for (const sample of eliteSamples) {
      for (let i = 0; i < this.dims; i++) {
        mean[i] += sample[i];
      }
    }
    for (let i = 0; i < this.dims; i++) mean[i] /= nElite;

    for (const sample of eliteSamples) {
      for (let i = 0; i < this.dims; i++) {
        for (let j = 0; j < this.dims; j++) {
          cov[i][j] += (sample[i] - mean[i]) * (sample[j] - mean[j]);
        }
      }
    }
    for (let i = 0; i < this.dims; i++) {
      for (let j = 0; j < this.dims; j++) {
        cov[i][j] = Math.max(cov[i][j] / nElite, 1e-4);
      }
    }

    this.means[0] = mean;
    this.covs[0] = cov;
    this.weights[0] = 1.0;
    for (let c = 1; c < this.components; c++) {
      this.weights[c] = 0.0;
    }
  }
}

/**
 * Cross-Entropy Importance Sampling
 * Iteratively optimizes proposal distribution to minimize variance
 */
export class CrossEntropyImportanceSampler {
  private proposal: ImportanceProposal;
  private eliteFraction: number = 0.1;
  private maxIterations: number = 10;
  private minEliteSize: number = 100;

  constructor(proposal: ImportanceProposal, eliteFraction: number = 0.1) {
    this.proposal = proposal;
    this.eliteFraction = eliteFraction;
  }

  /**
   * Run cross-entropy optimization
   */
  optimize(
    indicatorFn: (x: Float64Array) => number, // 1 if "rare event", 0 otherwise
    sampleSize: number,
    rng: () => number,
  ): { weights: Float64Array; samples: Float64Array[] } {
    const dims = this.proposal.dims;

    for (let iter = 0; iter < this.maxIterations; iter++) {
      // Generate samples from current proposal
      const samples: Float64Array[] = [];
      const scores: number[] = [];

      for (let i = 0; i < sampleSize; i++) {
        const x = this.proposal.sample(rng, dims);
        const score = indicatorFn(x);
        samples.push(x);
        scores.push(score);
      }

      // Select elite samples (top eliteFraction by score)
      const indices = scores
        .map((_, i) => i)
        .sort((a, b) => scores[b] - scores[a]);
      const nElite = Math.max(
        this.minEliteSize,
        Math.floor(sampleSize * this.eliteFraction),
      );
      const eliteSamples = indices.slice(0, nElite).map((i) => samples[i]);

      // Update proposal
      this.proposal.update(eliteSamples);

      // Check convergence
      const eliteScore =
        eliteSamples.length > 0
          ? eliteSamples.reduce((sum, s) => sum + indicatorFn(s), 0) /
            eliteSamples.length
          : 0;
      if (eliteScore > 0.9) break; // Found good proposal
    }

    // Generate final samples with optimized proposal
    const finalSamples: Float64Array[] = [];
    const finalWeights: Float64Array = new Float64Array(sampleSize);

    for (let i = 0; i < sampleSize; i++) {
      const x = this.proposal.sample(rng, dims);
      finalSamples.push(x);
      // Importance weight: f(x) / g(x) where f is target, g is proposal
      finalWeights[i] = Math.exp(
        this.proposal.logTargetDensity(x) - this.proposal.logDensity(x),
      );
    }

    return { weights: finalWeights, samples: finalSamples };
  }
}

// ============================================================================
// Conditional Monte Carlo
// ============================================================================

/**
 * Conditional Monte Carlo: E[Y] = E[E[Y|X]]
 * Useful when inner expectation can be computed analytically
 */
export interface ConditionalMC {
  /** Compute E[Y | X=x] analytically */
  conditionalExpectation(x: Float64Array): number;
  /** Generate outer variable X */
  generateOuter(rng: () => number, dims: number): Float64Array;
}

/**
 * Example: Asian option with conditional MC
 * Condition on the average of the path, inner expectation is Black-Scholes
 */
export function createAsianConditionalMC(
  spot: number,
  strike: number,
  rate: number,
  volatility: number,
  timeToMaturity: number,
  numSteps: number,
  isCall: boolean = true,
): ConditionalMC {
  return {
    conditionalExpectation(x: Float64Array): number {
      // x represents the average of the geometric Brownian motion path
      // For arithmetic Asian, no closed form. For geometric Asian:
      const geoMean = x[0]; // Assume first element is the geometric average
      const adjustedVol =
        volatility * Math.sqrt((2 * numSteps + 1) / (6 * (numSteps + 1)));
      const adjustedRate =
        0.5 *
        (rate - 0.5 * volatility * volatility + adjustedVol * adjustedVol);

      const d1 =
        (Math.log(geoMean / strike) +
          (adjustedRate + 0.5 * adjustedVol * adjustedVol) * timeToMaturity) /
        (adjustedVol * Math.sqrt(timeToMaturity));
      const d2 = d1 - adjustedVol * Math.sqrt(timeToMaturity);

      return isCall
        ? Math.exp(-rate * timeToMaturity) *
            (geoMean * Math.exp(adjustedRate * timeToMaturity) * normalCDF(d1) -
              strike * normalCDF(d2))
        : Math.exp(-rate * timeToMaturity) *
            (strike * normalCDF(-d2) -
              geoMean *
                Math.exp(adjustedRate * timeToMaturity) *
                normalCDF(-d1));
    },
    generateOuter(rng: () => number, _dims: number): Float64Array {
      // Generate the geometric average of the path
      // For GBM, log of geometric average is normal
      const geoLogMean =
        Math.log(spot) +
        (rate - 0.5 * volatility * volatility) * timeToMaturity * 0.5;
      const geoLogVar =
        (volatility * volatility * timeToMaturity * (2 * numSteps + 1)) /
        (6 * numSteps * (numSteps + 1));

      const u = rng();
      const u2 = rng();
      const z = Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * u2);
      const geoMean = Math.exp(geoLogMean + Math.sqrt(geoLogVar) * z);

      return new Float64Array([geoMean]);
    },
  };
}

// ============================================================================
// Neyman Optimal Allocation for Stratified Sampling
// ============================================================================

export interface StratumInfo {
  weight: number; // Proportion of samples in this stratum
  variance: number; // Estimated variance within stratum
  cost?: number; // Relative cost per sample (default 1)
}

export interface NeymanAllocation {
  samplesPerStratum: number[];
  totalVariance: number;
  efficiencyGain: number; // vs proportional allocation
}

/**
 * Compute optimal Neyman allocation for stratified sampling
 * n_h = N * (W_h * σ_h / c_h) / Σ(W_k * σ_k / c_k)
 * where W_h = stratum weight, σ_h = stratum std dev, c_h = cost per sample
 */
export function computeNeymanAllocation(
  strata: StratumInfo[],
  totalSamples: number,
): NeymanAllocation {
  // Compute allocation weights
  const allocWeights = strata.map((s) => {
    const cost = s.cost ?? 1;
    return (s.weight * Math.sqrt(s.variance)) / cost;
  });

  const totalWeight = allocWeights.reduce((a, b) => a + b, 0);

  const samplesPerStratum = allocWeights.map((w) =>
    Math.max(1, Math.round((totalSamples * w) / totalWeight)),
  );

  // Adjust to exactly totalSamples
  let sum = samplesPerStratum.reduce((a, b) => a + b, 0);
  while (sum < totalSamples) {
    // Add to stratum with largest weight
    let maxIdx = 0;
    for (let i = 1; i < allocWeights.length; i++) {
      if (allocWeights[i] > allocWeights[maxIdx]) maxIdx = i;
    }
    samplesPerStratum[maxIdx]++;
    sum++;
  }
  while (sum > totalSamples) {
    // Remove from stratum with smallest weight (but keep at least 1)
    let minIdx = -1;
    for (let i = 0; i < allocWeights.length; i++) {
      if (
        samplesPerStratum[i] > 1 &&
        (minIdx === -1 || allocWeights[i] < allocWeights[minIdx])
      ) {
        minIdx = i;
      }
    }
    if (minIdx === -1) break;
    samplesPerStratum[minIdx]--;
    sum--;
  }

  // Compute variance of estimator
  let totalVariance = 0;
  for (let i = 0; i < strata.length; i++) {
    const n_h = samplesPerStratum[i];
    totalVariance +=
      (strata[i].weight * strata[i].weight * strata[i].variance) / n_h;
  }

  // Variance under proportional allocation
  let propVariance = 0;
  for (let i = 0; i < strata.length; i++) {
    const n_h = totalSamples * strata[i].weight;
    propVariance +=
      (strata[i].weight * strata[i].weight * strata[i].variance) / n_h;
  }

  return {
    samplesPerStratum,
    totalVariance,
    efficiencyGain: propVariance / totalVariance,
  };
}

// ============================================================================
// Pilot Study for Variance Estimation
// ============================================================================

export interface PilotResult {
  strataVariances: number[];
  strataMeans: number[];
  overallMean: number;
  overallVariance: number;
  recommendedAllocation?: NeymanAllocation;
}

/**
 * Run pilot study to estimate stratum variances for optimal allocation
 */
export function runPilotStudy(
  payoffFn: (sample: Float64Array, pathIndex: number, dims: number) => number,
  strataBoundaries: number[][], // [dim][stratum] boundaries in [0,1]
  samplesPerStratum: number,
  rng: () => number,
  dims: number,
): PilotResult {
  const nStrata = strataBoundaries[0].length - 1;
  const strataVariances: number[] = new Array(nStrata).fill(0);
  const strataMeans: number[] = new Array(nStrata).fill(0);
  const strataCounts: number[] = new Array(nStrata).fill(0);

  const totalPilotSamples = samplesPerStratum * nStrata;
  const samples = new Float64Array(totalPilotSamples * dims);

  // Generate samples stratified across first dimension
  for (let s = 0; s < nStrata; s++) {
    for (let i = 0; i < samplesPerStratum; i++) {
      const idx = s * samplesPerStratum + i;
      // First dimension: stratified
      const u1 =
        strataBoundaries[0][s] +
        rng() * (strataBoundaries[0][s + 1] - strataBoundaries[0][s]);
      samples[idx * dims] = u1;
      // Other dimensions: random
      for (let d = 1; d < dims; d++) {
        samples[idx * dims + d] = rng();
      }
    }
  }

  // Evaluate payoffs
  for (let s = 0; s < nStrata; s++) {
    const stratumSamples: number[] = [];
    for (let i = 0; i < samplesPerStratum; i++) {
      const idx = s * samplesPerStratum + i;
      const payoff = payoffFn(samples, idx, dims);
      stratumSamples.push(payoff);
    }

    const mean = stratumSamples.reduce((a, b) => a + b, 0) / samplesPerStratum;
    const variance =
      stratumSamples.reduce((sum, x) => sum + (x - mean) ** 2, 0) /
      samplesPerStratum;

    strataMeans[s] = mean;
    strataVariances[s] = variance;
    strataCounts[s] = samplesPerStratum;
  }

  // Overall statistics
  const allPayoffs: number[] = [];
  for (let s = 0; s < nStrata; s++) {
    for (let i = 0; i < samplesPerStratum; i++) {
      const idx = s * samplesPerStratum + i;
      allPayoffs.push(payoffFn(samples, idx, dims));
    }
  }

  const overallMean = allPayoffs.reduce((a, b) => a + b, 0) / allPayoffs.length;
  const overallVariance =
    allPayoffs.reduce((sum, x) => sum + (x - overallMean) ** 2, 0) /
    allPayoffs.length;

  // Build stratum info for Neyman allocation
  const strata: StratumInfo[] = [];
  for (let s = 0; s < nStrata; s++) {
    strata.push({
      weight: 1 / nStrata, // Equal weight for uniform stratification
      variance: strataVariances[s],
    });
  }

  const recommendedAllocation = computeNeymanAllocation(
    strata,
    totalPilotSamples,
  );

  return {
    strataVariances,
    strataMeans,
    overallMean,
    overallVariance,
    recommendedAllocation,
  };
}

export default {
  ControlVariateEstimator,
  createBlackScholesControlVariate,
  createLinearControlVariate,
  GaussianMixtureProposal,
  CrossEntropyImportanceSampler,
  createAsianConditionalMC,
  computeNeymanAllocation,
  runPilotStudy,
};
