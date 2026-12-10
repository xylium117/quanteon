/**
 * Adaptive Sampling for Monte Carlo Simulation
 *
 * Implements:
 * 1. Dynamic sample allocation based on local error estimation
 * 2. Sequential Probability Ratio Test (SPRT) for early stopping
 * 3. Multi-fidelity Monte Carlo (coarse + fine grids)
 * 4. Adaptive stratified sampling with variance feedback
 */

import type {
  SamplingStrategy,
  SimulationConfig,
  ProgressCallbackData,
} from "../types";
import { createSeededRNG } from "../random/rng";
import { StatisticalAccumulator } from "../statistics/accumulator";

// ============================================================================
// Sequential Probability Ratio Test (SPRT)
// ============================================================================

export interface SprtConfig {
  /** Null hypothesis: mean <= theta0 */
  theta0: number;
  /** Alternative hypothesis: mean >= theta1 */
  theta1: number;
  /** Type I error (false positive) */
  alpha: number;
  /** Type II error (false negative) */
  beta: number;
  /** Minimum samples before testing */
  minSamples: number;
  /** Maximum samples */
  maxSamples: number;
}

export interface SprtResult {
  decision: "accept-h0" | "accept-h1" | "continue";
  logLikelihoodRatio: number;
  lowerBound: number;
  upperBound: number;
  samplesUsed: number;
}

/**
 * SPRT for testing if mean > threshold
 * H0: μ ≤ θ0 vs H1: μ ≥ θ1
 */
export class SequentialProbabilityRatioTest {
  private config: SprtConfig;
  private sum: number = 0;
  private sumSq: number = 0;
  private n: number = 0;
  private varianceEstimate: number = 1;

  constructor(config: SprtConfig) {
    this.config = config;
  }

  /**
   * Add a new observation and return current test result
   */
  addObservation(x: number): SprtResult {
    this.n++;
    this.sum += x;
    this.sumSq += x * x;

    const mean = this.sum / this.n;
    if (this.n > 1) {
      this.varianceEstimate = Math.max(
        1e-10,
        (this.sumSq - this.sum * mean) / (this.n - 1),
      );
    }

    // Only test after minimum samples
    if (this.n < this.config.minSamples) {
      return {
        decision: "continue",
        logLikelihoodRatio: 0,
        lowerBound: this.logBeta(),
        upperBound: this.logAlpha(),
        samplesUsed: this.n,
      };
    }

    // Log-likelihood ratio for normal distribution with known variance
    // LLR = n * (θ1 - θ0) * (mean - (θ0 + θ1)/2) / σ²
    const diff = this.config.theta1 - this.config.theta0;
    const center = (this.config.theta0 + this.config.theta1) / 2;
    const llr = (this.n * diff * (mean - center)) / this.varianceEstimate;

    const lower = this.logBeta();
    const upper = this.logAlpha();

    let decision: SprtResult["decision"] = "continue";
    if (llr <= lower) decision = "accept-h0";
    else if (llr >= upper) decision = "accept-h1";

    return {
      decision,
      logLikelihoodRatio: llr,
      lowerBound: lower,
      upperBound: upper,
      samplesUsed: this.n,
    };
  }

  private logAlpha(): number {
    return Math.log((1 - this.config.beta) / this.config.alpha);
  }

  private logBeta(): number {
    return Math.log(this.config.beta / (1 - this.config.alpha));
  }

  reset(): void {
    this.sum = 0;
    this.sumSq = 0;
    this.n = 0;
    this.varianceEstimate = 1;
  }

  getCurrentMean(): number {
    return this.n > 0 ? this.sum / this.n : 0;
  }

  getCurrentVariance(): number {
    return this.varianceEstimate;
  }
}

// ============================================================================
// Adaptive Stratified Sampling
// ============================================================================

export interface Stratum {
  id: number;
  bounds: [number, number]; // In [0, 1] for the first dimension
  weight: number; // Proportion of domain
  samples: number; // Samples allocated
  variance: number; // Estimated variance
  mean: number; // Estimated mean
}

export interface AdaptiveStratificationConfig {
  numStrata: number;
  minSamplesPerStratum: number;
  reallocateInterval: number; // Re-allocate every N samples
  pilotSamplesPerStratum: number;
  targetPrecision?: number; // Stop when estimated error < target
}

export class AdaptiveStratifiedSampler {
  private config: AdaptiveStratificationConfig;
  private strata: Stratum[];
  private totalSamples: number = 0;
  private accumulator: StatisticalAccumulator;
  private rng: () => number;

  constructor(
    config: AdaptiveStratificationConfig,
    rng: () => number = Math.random,
  ) {
    this.config = config;
    this.rng = rng;
    this.accumulator = new StatisticalAccumulator(10000);
    this.strata = this.initializeStrata();
  }

  private initializeStrata(): Stratum[] {
    const strata: Stratum[] = [];
    const stride = 1 / this.config.numStrata;
    for (let i = 0; i < this.config.numStrata; i++) {
      strata.push({
        id: i,
        bounds: [i * stride, (i + 1) * stride],
        weight: stride,
        samples: 0,
        variance: 1, // Initial guess
        mean: 0,
      });
    }
    return strata;
  }

  /**
   * Run pilot study to estimate initial stratum variances
   */
  runPilot(payoffFn: (u: number) => number): void {
    for (const stratum of this.strata) {
      const samples: number[] = [];
      for (let i = 0; i < this.config.pilotSamplesPerStratum; i++) {
        const u =
          stratum.bounds[0] +
          this.rng() * (stratum.bounds[1] - stratum.bounds[0]);
        samples.push(payoffFn(u));
      }

      const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
      const variance =
        samples.reduce((s, x) => s + (x - mean) ** 2, 0) / samples.length;

      stratum.mean = mean;
      stratum.variance = Math.max(variance, 1e-10);
      stratum.samples = this.config.pilotSamplesPerStratum;
    }
    this.totalSamples =
      this.config.numStrata * this.config.pilotSamplesPerStratum;
    this.reallocate();
  }

  /**
   * Neyman allocation: n_h ∝ W_h * σ_h
   */
  reallocate(): void {
    const weights = this.strata.map((s) => s.weight * Math.sqrt(s.variance));
    const totalWeight = weights.reduce((a, b) => a + b, 0);

    for (let i = 0; i < this.strata.length; i++) {
      const allocated = Math.max(
        this.config.minSamplesPerStratum,
        Math.round((this.totalSamples * weights[i]) / totalWeight),
      );
      this.strata[i].samples = allocated;
    }
  }

  /**
   * Generate next sample using current allocation
   */
  nextSample(): { u: number; stratumId: number; weight: number } {
    // Select stratum proportional to allocated samples
    const totalAllocated = this.strata.reduce((sum, s) => sum + s.samples, 0);
    const r = this.rng() * totalAllocated;

    let cumSum = 0;
    let selectedStratum = this.strata[0];
    for (const stratum of this.strata) {
      cumSum += stratum.samples;
      if (r < cumSum) {
        selectedStratum = stratum;
        break;
      }
    }

    const u =
      selectedStratum.bounds[0] +
      this.rng() * (selectedStratum.bounds[1] - selectedStratum.bounds[0]);
    return {
      u,
      stratumId: selectedStratum.id,
      weight:
        selectedStratum.weight / (selectedStratum.samples / totalAllocated),
    };
  }

  /**
   * Add observation and update statistics
   */
  addObservation(u: number, payoff: number, stratumId: number): void {
    const stratum = this.strata[stratumId];
    const n = stratum.samples;

    // Welford update for stratum statistics
    const delta = payoff - stratum.mean;
    stratum.mean += delta / n;
    stratum.variance =
      ((n - 1) * stratum.variance + delta * (payoff - stratum.mean)) / n;

    this.accumulator.push(payoff);
    this.totalSamples++;
  }

  /**
   * Check if we should reallocate
   */
  shouldReallocate(): boolean {
    return (
      this.totalSamples > 0 &&
      this.totalSamples % this.config.reallocateInterval === 0
    );
  }

  /**
   * Get current estimate and error bounds
   */
  getEstimate(): {
    mean: number;
    variance: number;
    standardError: number;
    confidenceInterval: [number, number];
  } {
    const stats = this.accumulator.computeDescriptiveStatistics();
    return {
      mean: stats.mean,
      variance: stats.variance,
      standardError: stats.standardError,
      confidenceInterval: [
        stats.confidenceInterval.lower,
        stats.confidenceInterval.upper,
      ],
    };
  }

  getStrata(): Stratum[] {
    return this.strata.map((s) => ({ ...s }));
  }
}

// ============================================================================
// Multi-Fidelity Monte Carlo
// ============================================================================

export interface FidelityModel {
  /** Evaluate model at given fidelity level */
  evaluate(u: Float64Array, fidelity: number): number;
  /** Cost ratio: cost(fidelity) / cost(0) */
  costRatio(fidelity: number): number;
  /** Variance ratio: var(fidelity) / var(0) */
  varianceRatio(fidelity: number): number;
}

export interface MultiFidelityConfig {
  maxFidelity: number;
  targetPrecision: number;
  pilotSamples: number;
  initialFidelity: number;
}

export class MultiFidelityMonteCarlo {
  private config: MultiFidelityConfig;
  private model: FidelityModel;
  private rng: () => number;

  // Estimated variances and costs per fidelity
  private variances: number[] = [];
  private costs: number[] = [];
  private means: number[] = [];

  constructor(
    model: FidelityModel,
    config: MultiFidelityConfig,
    rng: () => number = Math.random,
  ) {
    this.model = model;
    this.config = config;
    this.rng = rng;
  }

  /**
   * Run pilot study to estimate variances and costs at each fidelity
   */
  runPilot(dims: number): void {
    this.variances = new Array(this.config.maxFidelity + 1).fill(0);
    this.means = new Array(this.config.maxFidelity + 1).fill(0);
    this.costs = new Array(this.config.maxFidelity + 1).fill(0);

    for (let f = 0; f <= this.config.maxFidelity; f++) {
      const samples: number[] = [];
      for (let i = 0; i < this.config.pilotSamples; i++) {
        const u = new Float64Array(dims);
        for (let d = 0; d < dims; d++) u[d] = this.rng();
        samples.push(this.model.evaluate(u, f));
      }

      const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
      const variance =
        samples.reduce((s, x) => s + (x - mean) ** 2, 0) / samples.length;

      this.means[f] = mean;
      this.variances[f] = Math.max(variance, 1e-10);
      this.costs[f] = this.model.costRatio(f);
    }
  }

  /**
   * Compute optimal sample allocation using MLMC theory
   * N_f ∝ sqrt(Var_f / Cost_f) * (sum_k sqrt(Var_k * Cost_k)) / ε^2
   */
  computeOptimalAllocation(targetPrecision: number): number[] {
    const F = this.config.maxFidelity;
    const N = new Array(F + 1).fill(0);

    // MLMC variance decomposition: Var_f = Var[P_f - P_{f-1}]
    const diffVariances: number[] = [];
    diffVariances[0] = this.variances[0];
    for (let f = 1; f <= F; f++) {
      // Estimate variance of difference using correlation approximation
      // In practice, this needs paired samples
      diffVariances[f] = Math.max(this.variances[f] * 0.1, 1e-10); // Conservative
    }

    // Optimal allocation: N_f = 2/ε^2 * sqrt(V_f / C_f) * sum_k sqrt(V_k * C_k)
    const sumSqrtVC = diffVariances.reduce(
      (sum, v, f) => sum + Math.sqrt(v * this.costs[f]),
      0,
    );
    const factor = 2 / (targetPrecision * targetPrecision);

    for (let f = 0; f <= F; f++) {
      N[f] = Math.ceil(
        factor * Math.sqrt(diffVariances[f] / this.costs[f]) * sumSqrtVC,
      );
    }

    return N;
  }

  /**
   * Run multi-fidelity Monte Carlo
   */
  run(
    dims: number,
    targetPrecision: number,
    onProgress?: (data: ProgressCallbackData) => void,
  ): { mean: number; variance: number; totalCost: number } {
    this.runPilot(dims);
    const N = this.computeOptimalAllocation(targetPrecision);

    let totalSum = 0;
    let totalWeight = 0;
    let totalCost = 0;
    let totalSamples = 0;

    for (let f = 0; f <= this.config.maxFidelity; f++) {
      const n = N[f];
      if (n === 0) continue;

      let fidelitySum = 0;
      for (let i = 0; i < n; i++) {
        const u = new Float64Array(dims);
        for (let d = 0; d < dims; d++) u[d] = this.rng();

        if (f === 0) {
          fidelitySum += this.model.evaluate(u, 0);
        } else {
          // Use same random numbers for paired difference
          fidelitySum +=
            this.model.evaluate(u, f) - this.model.evaluate(u, f - 1);
        }
        totalSamples++;
      }

      const fidelityMean = fidelitySum / n;
      totalSum += fidelityMean;
      totalWeight += 1; // Each fidelity contributes 1 to telescoping sum
      totalCost += n * this.costs[f];

      if (onProgress) {
        onProgress({
          progress: (f / (this.config.maxFidelity + 1)) * 100,
          currentIteration: totalSamples,
          totalIterations: N.reduce((a, b) => a + b, 0),
          elapsedMs: 0,
          estimatedRemainingMs: 0,
        });
      }
    }

    return {
      mean: totalSum,
      variance: 0, // Would need proper variance estimation
      totalCost,
    };
  }
}

// ============================================================================
// Adaptive Sampling Strategy (Integrates with existing system)
// ============================================================================

export interface AdaptiveSamplingConfig {
  method: "sprt" | "adaptive-stratified" | "multi-fidelity";
  sprt?: SprtConfig;
  stratification?: AdaptiveStratificationConfig;
  multiFidelity?: MultiFidelityConfig;
  model?: FidelityModel;
}

export const adaptiveSamplingStrategy: SamplingStrategy = {
  name: "adaptive",
  description:
    "Adaptive sampling with SPRT early stopping and variance-based allocation",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    // This is a placeholder - adaptive sampling needs integration with the executor
    // The actual adaptive logic is in AdaptiveStratifiedSampler class
    const data = new Float64Array(n * dims);
    for (let i = 0; i < n; i++) {
      for (let d = 0; d < dims; d++) {
        data[i * dims + d] = rng();
      }
    }
    return data;
  },
};

// ============================================================================
// Integration with Executor
// ============================================================================

export interface AdaptiveExecutorOptions {
  config: SimulationConfig;
  onProgress?: (data: ProgressCallbackData) => void;
  sprtConfig?: SprtConfig;
  stratificationConfig?: AdaptiveStratificationConfig;
}

export interface AdaptiveExecutorResult {
  mean: number;
  variance: number;
  standardError: number;
  samplesUsed: number;
  earlyStopped: boolean;
  sprtDecision?: SprtResult["decision"];
}

/**
 * Adaptive Monte Carlo executor with SPRT early stopping
 */
export class AdaptiveMonteCarloExecutor {
  private options: AdaptiveExecutorOptions;
  private rng: () => number;
  private sprt?: SequentialProbabilityRatioTest;
  private stratifier?: AdaptiveStratifiedSampler;
  private payoffFn?: (
    sample: Float64Array,
    pathIndex: number,
    dims: number,
  ) => number;
  private dims: number = 0;

  constructor(
    options: AdaptiveExecutorOptions,
    rng: () => number = Math.random,
  ) {
    this.options = options;
    this.rng = rng;

    if (options.sprtConfig) {
      this.sprt = new SequentialProbabilityRatioTest(options.sprtConfig);
    }

    if (options.stratificationConfig) {
      this.stratifier = new AdaptiveStratifiedSampler(
        options.stratificationConfig,
        rng,
      );
    }
  }

  setPayoffFunction(
    fn: (sample: Float64Array, pathIndex: number, dims: number) => number,
    dims: number,
  ): void {
    this.payoffFn = fn;
    this.dims = dims;

    if (this.stratifier) {
      // Wrap payoff for 1D stratification
      this.stratifier.runPilot((u) => {
        const sample = new Float64Array(dims);
        sample[0] = u;
        for (let d = 1; d < dims; d++) sample[d] = this.rng();
        return fn(sample, 0, dims);
      });
    }
  }

  async execute(): Promise<AdaptiveExecutorResult> {
    const { iterations } = this.options.config;
    const sprt = this.sprt;
    const stratifier = this.stratifier;
    const payoffFn = this.payoffFn!;
    const dims = this.dims;

    const samples = new Float64Array(iterations * dims);
    let samplesUsed = 0;
    let earlyStopped = false;
    let sprtDecision: SprtResult["decision"] | undefined;

    for (let i = 0; i < iterations; i++) {
      // Generate sample (stratified or standard)
      let u: Float64Array;
      let stratumId = 0;

      if (stratifier) {
        const result = stratifier.nextSample();
        u = new Float64Array(dims);
        u[0] = result.u;
        for (let d = 1; d < dims; d++) u[d] = this.rng();
        stratumId = result.stratumId;
      } else {
        u = new Float64Array(dims);
        for (let d = 0; d < dims; d++) u[d] = this.rng();
      }

      // Store sample
      for (let d = 0; d < dims; d++) {
        samples[i * dims + d] = u[d];
      }

      // Evaluate payoff
      const payoff = payoffFn(samples, i, dims);
      samplesUsed++;

      // Update stratifier
      if (stratifier) {
        stratifier.addObservation(u[0], payoff, stratumId);

        if (stratifier.shouldReallocate()) {
          stratifier.reallocate();
        }
      }

      // SPRT check
      if (sprt) {
        const sprtResult = sprt.addObservation(payoff);
        if (sprtResult.decision !== "continue") {
          earlyStopped = true;
          sprtDecision = sprtResult.decision;
          break;
        }
      }

      // Progress callback
      if (this.options.onProgress && i % 1000 === 0) {
        this.options.onProgress({
          progress: (i / iterations) * 100,
          currentIteration: i,
          totalIterations: iterations,
          elapsedMs: 0,
          estimatedRemainingMs: 0,
        });
      }
    }

    // Compute final statistics
    const validSamples = samplesUsed;
    const payoffs = new Array(validSamples);
    for (let i = 0; i < validSamples; i++) {
      payoffs[i] = payoffFn(samples, i, dims);
    }

    const mean = payoffs.reduce((a, b) => a + b, 0) / validSamples;
    const variance =
      payoffs.reduce((s, x) => s + (x - mean) ** 2, 0) / validSamples;
    const standardError = Math.sqrt(variance / validSamples);

    return {
      mean,
      variance,
      standardError,
      samplesUsed: validSamples,
      earlyStopped,
      sprtDecision,
    };
  }
}

export default {
  SequentialProbabilityRatioTest,
  AdaptiveStratifiedSampler,
  MultiFidelityMonteCarlo,
  AdaptiveMonteCarloExecutor,
  adaptiveSamplingStrategy,
};
