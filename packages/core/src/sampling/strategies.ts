/**
 * Sampling Strategies for Monte Carlo Simulation
 *
 * Implements:
 * 1. Standard Monte Carlo
 * 2. Stratified Sampling
 * 3. Latin Hypercube Sampling (LHS)
 * 4. Antithetic Variates
 * 5. Importance Sampling
 */

import type { SamplingMethod, SamplingStrategy } from "../types";
import { shuffle } from "../random/rng";
import { simdUniformBatch } from "../simd";
import {
  sobolStrategy,
  haltonStrategy,
  faureStrategy,
  randomizedQmcStrategy,
} from "./quasiMonteCarlo";
import { adaptiveSamplingStrategy } from "./adaptiveSampling";

export interface SamplingMethodInfo {
  id: SamplingMethod;
  name: string;
  description: string;
  advantages: string[];
  limitations: string[];
  recommendedFor: string;
}

export const SAMPLING_METHODS_INFO: Record<SamplingMethod, SamplingMethodInfo> =
  {
    "monte-carlo": {
      id: "monte-carlo",
      name: "Standard Monte Carlo (IID)",
      description:
        "Generates independent and identically distributed (I.I.D.) pseudo-random samples across the unit hypercube.",
      advantages: [
        "Simple, unbiased, dimension-independent convergence rate O(1/√N)",
        "No curse of dimensionality",
        "Universal applicability across all model types",
      ],
      limitations: [
        "Relatively slow convergence rate",
        "Sample clustering and empty regions (gap variance)",
      ],
      recommendedFor:
        "Baseline simulations, general exploratory modeling, high-dimensional spaces.",
    },
    stratified: {
      id: "stratified",
      name: "Stratified Sampling",
      description:
        "Divides the sample space into non-overlapping strata and samples proportionally within each stratum.",
      advantages: [
        "Guarantees proportional representation across all sub-intervals",
        "Systematically reduces between-strata variance",
      ],
      limitations: [
        "Number of strata grows exponentially with dimensions (K^d)",
        "Requires knowing optimal partition boundaries",
      ],
      recommendedFor:
        "Low-to-moderate dimensional models where uniform domain coverage is crucial.",
    },
    "latin-hypercube": {
      id: "latin-hypercube",
      name: "Latin Hypercube Sampling (LHS)",
      description:
        "Partitions each dimension into N intervals and permutes assignments so each 1D projection has exactly one sample per interval.",
      advantages: [
        "Exceptional space-filling properties without exponential stratum growth",
        "Ensures full marginal coverage of every input variable",
        "Faster convergence for additive and monotonic response surfaces",
      ],
      limitations: [
        "Cannot guarantee absence of multi-dimensional correlation artifacts in small samples",
        "Does not improve convergence for highly non-monotonic or non-additive interactions as dramatically",
      ],
      recommendedFor:
        "Sensitivity analysis, design of computer experiments, multi-parameter engineering simulations.",
    },
    antithetic: {
      id: "antithetic",
      name: "Antithetic Variates",
      description:
        "Generates pairs of negatively correlated samples (U and 1-U) to cancel out monotonic variance components.",
      advantages: [
        "Simple variance reduction technique with zero computational overhead",
        "Dramatic variance reduction when model response is monotonic in inputs",
        "Preserves exact sample expectation and unbiasedness",
      ],
      limitations: [
        "Requires even number of iterations",
        "Ineffective or counter-productive if model response is symmetric/even around center",
      ],
      recommendedFor:
        "Monotonic financial payoff pricing, queue throughput, monotonic reliability calculations.",
    },
    importance: {
      id: "importance",
      name: "Importance Sampling",
      description:
        "Samples from a biased proposal distribution g(x) focused on critical/rare events, weighted by the likelihood ratio f(x)/g(x).",
      advantages: [
        "Drastically reduces variance for estimating rare-event probabilities (e.g. 1 in 10,000)",
        "Enables accurate tail risk and extreme value estimation with orders of magnitude fewer iterations",
      ],
      limitations: [
        "Poor choice of proposal distribution can lead to infinite variance or degenerate weights",
        "Requires analytical or numerical likelihood ratio evaluation",
      ],
      recommendedFor:
        "Rare disaster risk analysis, high-reliability safety engineering, deep out-of-the-money option pricing.",
    },
    sobol: {
      id: "sobol",
      name: "Sobol Sequence (QMC)",
      description:
        "Low-discrepancy Sobol sequence with Owen scrambling for faster convergence O((log N)^d / N).",
      advantages: [
        "Faster convergence than MC for smooth integrands",
        "Excellent space-filling properties in high dimensions",
        "Owen scrambling preserves low-discrepancy while adding randomization",
      ],
      limitations: [
        "Convergence advantage diminishes for non-smooth / discontinuous payoffs",
        "Higher dimensional projections can have correlations",
        "More complex to implement correctly",
      ],
      recommendedFor:
        "Smooth financial payoffs (European, Asian options), high-dimensional integration, sensitivity analysis.",
    },
    halton: {
      id: "halton",
      name: "Halton Sequence (QMC)",
      description:
        "Low-discrepancy Halton sequence using prime bases for each dimension.",
      advantages: [
        "Simple to implement and understand",
        "Good low-discrepancy properties for low dimensions",
        "No parameter tuning required",
      ],
      limitations: [
        "Degrades significantly in high dimensions (correlation between dimensions)",
        "Slower convergence than Sobol for d > 5",
        "Not suitable for dimensions > 20 without modifications",
      ],
      recommendedFor:
        "Low-dimensional problems (d < 10), educational purposes, quick prototyping.",
    },
    faure: {
      id: "faure",
      name: "Faure Sequence (QMC)",
      description:
        "Base-2 digital net (Faure sequence) with good 2D projections.",
      advantages: [
        "Simple base-2 arithmetic",
        "Good equidistribution properties",
        "Suitable for scrambling",
      ],
      limitations: [
        "Less commonly used than Sobol/Halton",
        "Limited direction numbers for high dimensions",
      ],
      recommendedFor: "Specialized QMC applications, research comparison.",
    },
    "randomized-qmc": {
      id: "randomized-qmc",
      name: "Randomized QMC (Sobol + Shift + Scramble)",
      description:
        "Sobol sequence with random digital shift and Owen scrambling for unbiased estimation with variance reduction.",
      advantages: [
        "Unbiased estimator with confidence intervals",
        "Combines QMC convergence with MC statistical validity",
        "Best of both worlds for smooth problems",
      ],
      limitations: [
        "Requires multiple randomizations for variance estimation",
        "More computational overhead than plain QMC",
      ],
      recommendedFor:
        "Production QMC applications requiring statistical guarantees, regulatory environments.",
    },
    adaptive: {
      id: "adaptive",
      name: "Adaptive Sampling (SPRT + Stratification)",
      description:
        "Adaptive allocation with Sequential Probability Ratio Test for early stopping and Neyman optimal stratification.",
      advantages: [
        "Early stopping when confidence reached",
        "Optimal sample allocation to high-variance regions",
        "Can reduce samples by 50%+ for same precision",
      ],
      limitations: [
        "Requires pilot runs for variance estimation",
        "Additional algorithmic complexity",
        "SPRT assumes known variance structure",
      ],
      recommendedFor:
        "Expensive simulations, rare event estimation, real-time risk monitoring.",
    },
  };

/**
 * Standard Monte Carlo Sampling: IID Uniform in [0, 1)^d
 */
export const standardMonteCarloStrategy: SamplingStrategy = {
  name: "monte-carlo",
  description: "Pure pseudo-random IID sampling.",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    const total = n * dims;
    const data = new Float64Array(total);
    // Use SIMD-accelerated batch generation
    const batch = simdUniformBatch(total, rng);
    data.set(batch);
    return data;
  },
};

/**
 * Stratified Sampling
 */
export const stratifiedStrategy: SamplingStrategy = {
  name: "stratified",
  description: "Uniform sampling within partitioned strata.",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    const data = new Float64Array(n * dims);
    for (let d = 0; d < dims; d++) {
      // Stratify each dimension into n intervals [i/n, (i+1)/n]
      const perm = new Array(n);
      for (let i = 0; i < n; i++) perm[i] = i;
      shuffle(perm, rng);

      for (let i = 0; i < n; i++) {
        const stratum = perm[i];
        const val = (stratum + rng()) / n;
        data[i * dims + d] = val;
      }
    }
    return data;
  },
};

/**
 * Latin Hypercube Sampling (LHS)
 */
export const latinHypercubeStrategy: SamplingStrategy = {
  name: "latin-hypercube",
  description: "Random Latin Hypercube space-filling sampling.",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    const data = new Float64Array(n * dims);
    for (let d = 0; d < dims; d++) {
      const perm = new Int32Array(n);
      for (let i = 0; i < n; i++) perm[i] = i;

      // Fisher-Yates permutation for dimension d
      for (let i = n - 1; i > 0; i--) {
        const j = Math.floor(rng() * (i + 1));
        const tmp = perm[i];
        perm[i] = perm[j];
        perm[j] = tmp;
      }

      for (let i = 0; i < n; i++) {
        const u = rng();
        const value = (perm[i] + u) / n;
        data[i * dims + d] = value;
      }
    }
    return data;
  },
};

/**
 * Antithetic Variates Sampling
 * Returns pairs (u_i, 1 - u_i)
 */
export const antitheticStrategy: SamplingStrategy = {
  name: "antithetic",
  description: "Negative correlation variate pairing.",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    const data = new Float64Array(n * dims);
    const half = Math.floor(n / 2);

    for (let i = 0; i < half; i++) {
      for (let d = 0; d < dims; d++) {
        const u = rng();
        data[2 * i * dims + d] = u;
        data[(2 * i + 1) * dims + d] = 1 - u;
      }
    }

    if (n % 2 !== 0) {
      const last = n - 1;
      for (let d = 0; d < dims; d++) {
        data[last * dims + d] = rng();
      }
    }

    return data;
  },
};

/**
 * Weighted Importance Sampling helper using Beta(alpha, 1) proposal g(u) = alpha * u^(alpha - 1).
 * Returns BOTH proposal samples `samples` AND exact likelihood-ratio weights `w = 1 / g(u)`.
 */
export function generateImportanceSamplesWithWeights(
  n: number,
  dims: number,
  rng: () => number,
  alpha: number = 2.0,
): { samples: Float64Array; weights: Float64Array } {
  const total = n * dims;
  const samples = new Float64Array(total);
  const weights = new Float64Array(n).fill(1);
  const invAlpha = 1 / alpha;
  for (let i = 0; i < n; i++) {
    let w = 1;
    for (let d = 0; d < dims; d++) {
      const u = Math.max(rng(), 1e-15);
      const x = Math.pow(u, invAlpha);
      samples[i * dims + d] = x;
      w *= Math.pow(x, 1 - alpha) / alpha;
    }
    weights[i] = w;
  }
  return { samples, weights };
}

/**
 * Importance Sampling strategy (unweighted interface returns unbiased samples;
 * call `generateImportanceSamplesWithWeights` for biased proposal + likelihood ratios).
 */
export const importanceSamplingStrategy: SamplingStrategy = {
  name: "importance",
  description: "Importance distribution sampling with likelihood ratio.",
  generate(n: number, dims: number, rng: () => number): Float64Array {
    // SamplingStrategy.generate has no weight return channel; never silently bias E[U] away from 0.5.
    const total = n * dims;
    const data = new Float64Array(total);
    for (let i = 0; i < total; i++) {
      data[i] = rng();
    }
    return data;
  },
};

export const SAMPLING_STRATEGIES: Record<SamplingMethod, SamplingStrategy> = {
  "monte-carlo": standardMonteCarloStrategy,
  stratified: stratifiedStrategy,
  "latin-hypercube": latinHypercubeStrategy,
  antithetic: antitheticStrategy,
  importance: importanceSamplingStrategy,
  sobol: sobolStrategy,
  halton: haltonStrategy,
  faure: faureStrategy,
  "randomized-qmc": randomizedQmcStrategy,
  adaptive: adaptiveSamplingStrategy,
};

export function getSamplingStrategy(method: SamplingMethod): SamplingStrategy {
  const strategy = SAMPLING_STRATEGIES[method];
  if (!strategy) {
    throw new Error(`Unknown sampling method: ${method}`);
  }
  return strategy;
}
