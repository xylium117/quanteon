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

import type { SamplingMethod, SamplingStrategy } from '../types';
import { shuffle } from '../random/rng';

export interface SamplingMethodInfo {
  id: SamplingMethod;
  name: string;
  description: string;
  advantages: string[];
  limitations: string[];
  recommendedFor: string;
}

export const SAMPLING_METHODS_INFO: Record<SamplingMethod, SamplingMethodInfo> = {
  'monte-carlo': {
    id: 'monte-carlo',
    name: 'Standard Monte Carlo (IID)',
    description: 'Generates independent and identically distributed (I.I.D.) pseudo-random samples across the unit hypercube.',
    advantages: [
      'Simple, unbiased, dimension-independent convergence rate O(1/√N)',
      'No curse of dimensionality',
      'Universal applicability across all model types',
    ],
    limitations: [
      'Relatively slow convergence rate',
      'Sample clustering and empty regions (gap variance)',
    ],
    recommendedFor: 'Baseline simulations, general exploratory modeling, high-dimensional spaces.',
  },
  'stratified': {
    id: 'stratified',
    name: 'Stratified Sampling',
    description: 'Divides the sample space into non-overlapping strata and samples proportionally within each stratum.',
    advantages: [
      'Guarantees proportional representation across all sub-intervals',
      'Systematically reduces between-strata variance',
    ],
    limitations: [
      'Number of strata grows exponentially with dimensions (K^d)',
      'Requires knowing optimal partition boundaries',
    ],
    recommendedFor: 'Low-to-moderate dimensional models where uniform domain coverage is crucial.',
  },
  'latin-hypercube': {
    id: 'latin-hypercube',
    name: 'Latin Hypercube Sampling (LHS)',
    description: 'Partitions each dimension into N intervals and permutes assignments so each 1D projection has exactly one sample per interval.',
    advantages: [
      'Exceptional space-filling properties without exponential stratum growth',
      'Ensures full marginal coverage of every input variable',
      'Faster convergence for additive and monotonic response surfaces',
    ],
    limitations: [
      'Cannot guarantee absence of multi-dimensional correlation artifacts in small samples',
      'Does not improve convergence for highly non-monotonic or non-additive interactions as dramatically',
    ],
    recommendedFor: 'Sensitivity analysis, design of computer experiments, multi-parameter engineering simulations.',
  },
  'antithetic': {
    id: 'antithetic',
    name: 'Antithetic Variates',
    description: 'Generates pairs of negatively correlated samples (U and 1-U) to cancel out monotonic variance components.',
    advantages: [
      'Simple variance reduction technique with zero computational overhead',
      'Dramatic variance reduction when model response is monotonic in inputs',
      'Preserves exact sample expectation and unbiasedness',
    ],
    limitations: [
      'Requires even number of iterations',
      'Ineffective or counter-productive if model response is symmetric/even around center',
    ],
    recommendedFor: 'Monotonic financial payoff pricing, queue throughput, monotonic reliability calculations.',
  },
  'importance': {
    id: 'importance',
    name: 'Importance Sampling',
    description: 'Samples from a biased proposal distribution g(x) focused on critical/rare events, weighted by the likelihood ratio f(x)/g(x).',
    advantages: [
      'Drastically reduces variance for estimating rare-event probabilities (e.g. 1 in 10,000)',
      'Enables accurate tail risk and extreme value estimation with orders of magnitude fewer iterations',
    ],
    limitations: [
      'Poor choice of proposal distribution can lead to infinite variance or degenerate weights',
      'Requires analytical or numerical likelihood ratio evaluation',
    ],
    recommendedFor: 'Rare disaster risk analysis, high-reliability safety engineering, deep out-of-the-money option pricing.',
  },
};

/**
 * Standard Monte Carlo Sampling: IID Uniform in [0, 1)^d
 */
export const standardMonteCarloStrategy: SamplingStrategy = {
  name: 'monte-carlo',
  description: 'Pure pseudo-random IID sampling.',
  generate(n: number, dims: number, rng: () => number): Float64Array {
    const total = n * dims;
    const data = new Float64Array(total);
    for (let i = 0; i < total; i++) {
      data[i] = rng();
    }
    return data;
  },
};

/**
 * Stratified Sampling
 */
export const stratifiedStrategy: SamplingStrategy = {
  name: 'stratified',
  description: 'Uniform sampling within partitioned strata.',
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
  name: 'latin-hypercube',
  description: 'Random Latin Hypercube space-filling sampling.',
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
  name: 'antithetic',
  description: 'Negative correlation variate pairing.',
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
 * Importance Sampling (Proposal shift with likelihood weights)
 */
export const importanceSamplingStrategy: SamplingStrategy = {
  name: 'importance',
  description: 'Importance distribution sampling with likelihood ratio.',
  generate(n: number, dims: number, rng: () => number): Float64Array {
    // Generate uniform samples with shifted distribution towards upper tail
    const data = new Float64Array(n * dims);
    for (let i = 0; i < n; i++) {
      for (let d = 0; d < dims; d++) {
        // Power transform to bias samples towards extremes while retaining coverage
        const u = rng();
        data[i * dims + d] = Math.pow(u, 0.5);
      }
    }
    return data;
  },
};

export const SAMPLING_STRATEGIES: Record<SamplingMethod, SamplingStrategy> = {
  'monte-carlo': standardMonteCarloStrategy,
  'stratified': stratifiedStrategy,
  'latin-hypercube': latinHypercubeStrategy,
  'antithetic': antitheticStrategy,
  'importance': importanceSamplingStrategy,
};

export function getSamplingStrategy(method: SamplingMethod): SamplingStrategy {
  const strategy = SAMPLING_STRATEGIES[method];
  if (!strategy) {
    throw new Error(`Unknown sampling method: ${method}`);
  }
  return strategy;
}
