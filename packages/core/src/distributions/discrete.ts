/**
 * Discrete Probability Distributions
 */

import {
  logFactorial,
  logCombinations,
  incompleteBeta,
  lowerIncompleteGamma,
} from "./mathUtils";
import { sampleGamma } from "./continuous";
import type { DistributionDefinition } from "../types";

// 1. Bernoulli Distribution
export const bernoulliDistribution: DistributionDefinition = {
  type: "bernoulli",
  name: "Bernoulli",
  category: "discrete",
  description: "Single binary trial with success probability p.",
  parameters: [
    {
      name: "p",
      label: "Success Probability (p)",
      type: "probability",
      defaultValue: 0.5,
      min: 0,
      max: 1,
      description: "Probability of outcome 1 (0 <= p <= 1)",
      validator: (v) => typeof v === "number" && v >= 0 && v <= 1,
    },
  ],
  support: { min: 0, max: 1 },
  pdf: (x, params) => {
    const p = params.p ?? 0.5;
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6) return 0;
    if (k === 1) return p;
    if (k === 0) return 1 - p;
    return 0;
  },
  cdf: (x, params) => {
    const p = params.p ?? 0.5;
    if (x < 0) return 0;
    if (x < 1) return 1 - p;
    return 1;
  },
  mean: (params) => params.p ?? 0.5,
  variance: (params) => {
    const p = params.p ?? 0.5;
    return p * (1 - p);
  },
  sample: (params, rng) => {
    const p = params.p ?? 0.5;
    return rng() < p ? 1 : 0;
  },
};

// 2. Binomial Distribution
export const binomialDistribution: DistributionDefinition = {
  type: "binomial",
  name: "Binomial",
  category: "discrete",
  description:
    "Number of successes in n independent Bernoulli trials with probability p.",
  parameters: [
    {
      name: "trials",
      label: "Trials (n)",
      type: "integer",
      defaultValue: 20,
      min: 1,
      description: "Number of independent trials (n >= 1)",
      validator: (v) => typeof v === "number" && Number.isInteger(v) && v >= 1,
    },
    {
      name: "p",
      label: "Success Probability (p)",
      type: "probability",
      defaultValue: 0.5,
      min: 0,
      max: 1,
      description: "Probability of success on each trial",
      validator: (v) => typeof v === "number" && v >= 0 && v <= 1,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, params) => {
    const n = Math.round(params.trials ?? 20);
    const p = params.p ?? 0.5;
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6 || k < 0 || k > n) return 0;
    if (p === 0) return k === 0 ? 1 : 0;
    if (p === 1) return k === n ? 1 : 0;

    const logPmf =
      logCombinations(n, k) + k * Math.log(p) + (n - k) * Math.log(1 - p);
    return Math.exp(logPmf);
  },
  cdf: (x, params) => {
    const n = Math.round(params.trials ?? 20);
    const p = params.p ?? 0.5;
    const k = Math.floor(x);
    if (k < 0) return 0;
    if (k >= n) return 1;
    // Regularized incomplete beta relation: P(X <= k) = I_{1-p}(n - k, k + 1)
    return incompleteBeta(1 - p, n - k, k + 1);
  },
  mean: (params) => (params.trials ?? 20) * (params.p ?? 0.5),
  variance: (params) => {
    const n = params.trials ?? 20;
    const p = params.p ?? 0.5;
    return n * p * (1 - p);
  },
  sample: (params, rng) => {
    const n = Math.round(params.trials ?? 20);
    const p = params.p ?? 0.5;
    if (p <= 0) return 0;
    if (p >= 1) return n;

    // Direct Bernoulli summation for moderate n
    if (n <= 50) {
      let count = 0;
      for (let i = 0; i < n; i++) {
        if (rng() < p) count++;
      }
      return count;
    }

    // Normal approximation with continuity correction for large n
    const mean = n * p;
    const variance = n * p * (1 - p);
    const std = Math.sqrt(variance);
    const u1 = Math.max(1e-12, rng());
    const u2 = rng();
    const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
    const sample = Math.round(mean + std * z);
    return Math.max(0, Math.min(n, sample));
  },
};

// 3. Poisson Distribution
export const poissonDistribution: DistributionDefinition = {
  type: "poisson",
  name: "Poisson",
  category: "discrete",
  description:
    "Number of occurrences of rare independent events within a fixed interval.",
  parameters: [
    {
      name: "lambda",
      label: "Rate / Mean (λ)",
      type: "positive",
      defaultValue: 4,
      step: 0.1,
      min: 1e-4,
      description: "Expected number of events (λ > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, params) => {
    const lambda = params.lambda ?? 4;
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6 || k < 0 || lambda <= 0) return 0;
    const logPmf = k * Math.log(lambda) - lambda - logFactorial(k);
    return Math.exp(logPmf);
  },
  cdf: (x, params) => {
    const lambda = params.lambda ?? 4;
    const k = Math.floor(x);
    if (k < 0) return 0;
    // P(X <= k) = Q(k+1, lambda) = 1 - P(k+1, lambda)
    return 1 - lowerIncompleteGamma(k + 1, lambda);
  },
  mean: (params) => params.lambda ?? 4,
  variance: (params) => params.lambda ?? 4,
  sample: (params, rng) => {
    const lambda = params.lambda ?? 4;
    if (lambda < 30) {
      // Knuth's algorithm
      const L = Math.exp(-lambda);
      let k = 0;
      let p = 1;
      do {
        k++;
        p *= rng();
      } while (p > L);
      return k - 1;
    }
    // Gaussian approximation for large lambda
    const u1 = Math.max(1e-12, rng());
    const u2 = rng();
    const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
    return Math.max(0, Math.round(lambda + Math.sqrt(lambda) * z));
  },
};

// 4. Geometric Distribution
export const geometricDistribution: DistributionDefinition = {
  type: "geometric",
  name: "Geometric",
  category: "discrete",
  description: "Number of Bernoulli trials needed to obtain the first success.",
  parameters: [
    {
      name: "p",
      label: "Success Probability (p)",
      type: "probability",
      defaultValue: 0.3,
      min: 1e-4,
      max: 1,
      description: "Probability of success on each trial (0 < p <= 1)",
      validator: (v) => typeof v === "number" && v > 0 && v <= 1,
    },
  ],
  support: { min: 1, max: "+inf" },
  pdf: (x, params) => {
    const p = params.p ?? 0.3;
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6 || k < 1) return 0;
    return Math.pow(1 - p, k - 1) * p;
  },
  cdf: (x, params) => {
    const p = params.p ?? 0.3;
    const k = Math.floor(x);
    if (k < 1) return 0;
    return 1 - Math.pow(1 - p, k);
  },
  mean: (params) => 1 / (params.p ?? 0.3),
  variance: (params) => {
    const p = params.p ?? 0.3;
    return (1 - p) / (p * p);
  },
  sample: (params, rng) => {
    const p = params.p ?? 0.3;
    const u = Math.max(1e-12, rng());
    return Math.ceil(Math.log(u) / Math.log(1 - p));
  },
};

// 5. Negative Binomial Distribution
export const negativeBinomialDistribution: DistributionDefinition = {
  type: "negative-binomial",
  name: "Negative Binomial",
  category: "discrete",
  description:
    "Number of failures before observing r successes in Bernoulli trials.",
  parameters: [
    {
      name: "r",
      label: "Target Successes (r)",
      type: "positive",
      defaultValue: 5,
      min: 1,
      description: "Target number of successes (r >= 1)",
      validator: (v) => typeof v === "number" && v > 0,
    },
    {
      name: "p",
      label: "Success Probability (p)",
      type: "probability",
      defaultValue: 0.4,
      min: 1e-4,
      max: 1,
      description: "Probability of success on each trial",
      validator: (v) => typeof v === "number" && v > 0 && v <= 1,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, params) => {
    const r = params.r ?? 5;
    const p = params.p ?? 0.4;
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6 || k < 0) return 0;
    const logPmf =
      logCombinations(k + r - 1, k) + r * Math.log(p) + k * Math.log(1 - p);
    return Math.exp(logPmf);
  },
  cdf: (x, params) => {
    const r = params.r ?? 5;
    const p = params.p ?? 0.4;
    const k = Math.floor(x);
    if (k < 0) return 0;
    return incompleteBeta(p, r, k + 1);
  },
  mean: (params) => {
    const r = params.r ?? 5;
    const p = params.p ?? 0.4;
    return (r * (1 - p)) / p;
  },
  variance: (params) => {
    const r = params.r ?? 5;
    const p = params.p ?? 0.4;
    return (r * (1 - p)) / (p * p);
  },
  sample: (params, rng) => {
    const r = params.r ?? 5;
    const p = params.p ?? 0.4;
    // Gamma-Poisson mixture: lambda ~ Gamma(r, (1-p)/p)
    const scale = (1 - p) / p;
    const lambda = sampleGamma(r, scale, rng);
    return poissonDistribution.sample({ lambda }, rng);
  },
};

// 6. Discrete Uniform Distribution
export const discreteUniformDistribution: DistributionDefinition = {
  type: "discrete-uniform",
  name: "Discrete Uniform",
  category: "discrete",
  description:
    "Equal probability across integer values from min (a) to max (b) inclusive.",
  parameters: [
    {
      name: "min",
      label: "Minimum (a)",
      type: "integer",
      defaultValue: 1,
      description: "Lower integer bound",
      validator: (v) => typeof v === "number" && Number.isInteger(v),
    },
    {
      name: "max",
      label: "Maximum (b)",
      type: "integer",
      defaultValue: 6,
      description: "Upper integer bound (b >= a)",
      validator: (v) => typeof v === "number" && Number.isInteger(v),
    },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, params) => {
    const a = Math.round(params.min ?? 1);
    const b = Math.round(params.max ?? 6);
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-6 || k < a || k > b || b < a) return 0;
    return 1 / (b - a + 1);
  },
  cdf: (x, params) => {
    const a = Math.round(params.min ?? 1);
    const b = Math.round(params.max ?? 6);
    const k = Math.floor(x);
    if (k < a) return 0;
    if (k >= b) return 1;
    return (k - a + 1) / (b - a + 1);
  },
  mean: (params) => {
    const a = params.min ?? 1;
    const b = params.max ?? 6;
    return (a + b) / 2;
  },
  variance: (params) => {
    const a = params.min ?? 1;
    const b = params.max ?? 6;
    const n = b - a + 1;
    return (n * n - 1) / 12;
  },
  sample: (params, rng) => {
    const a = Math.round(params.min ?? 1);
    const b = Math.round(params.max ?? 6);
    const n = b - a + 1;
    return a + Math.floor(rng() * n);
  },
};

// 7. Categorical Distribution
export const categoricalDistribution: DistributionDefinition = {
  type: "categorical",
  name: "Categorical",
  category: "discrete",
  description:
    "Models outcomes among K distinct discrete categories with arbitrary weights.",
  parameters: [
    {
      name: "categories",
      label: "Categories (K)",
      type: "integer",
      defaultValue: 4,
      min: 2,
      max: 20,
      description: "Number of discrete categories",
      validator: (v) => typeof v === "number" && v >= 2,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, params) => {
    const k = Math.round(params.categories ?? 4);
    const val = Math.round(x);
    if (Math.abs(x - val) > 1e-6 || val < 0 || val >= k) return 0;
    return 1 / k;
  },
  cdf: (x, params) => {
    const k = Math.round(params.categories ?? 4);
    const val = Math.floor(x);
    if (val < 0) return 0;
    if (val >= k) return 1;
    return (val + 1) / k;
  },
  mean: (params) => {
    const k = params.categories ?? 4;
    return (k - 1) / 2;
  },
  variance: (params) => {
    const k = params.categories ?? 4;
    return (k * k - 1) / 12;
  },
  sample: (params, rng) => {
    const k = Math.max(2, Math.round(params.categories ?? 4));
    return Math.floor(rng() * k);
  },
};

function logFact(n: number): number {
  let s = 0;
  for (let i = 2; i <= n; i++) s += Math.log(i);
  return s;
}

function logChoose(n: number, k: number): number {
  if (k < 0 || k > n) return Number.NEGATIVE_INFINITY;
  return logFact(n) - logFact(k) - logFact(n - k);
}

export const hypergeometricDistribution: DistributionDefinition = {
  type: "hypergeometric",
  name: "Hypergeometric",
  category: "discrete",
  description: "Number of successes in n draws without replacement from a population of size N containing K successes.",
  parameters: [
    { name: "population", label: "Population (N)", type: "integer", defaultValue: 50, min: 1, step: 1, description: "Total population size N", validator: (v) => typeof v === "number" && v >= 1 && Number.isInteger(v) },
    { name: "successes", label: "Successes (K)", type: "integer", defaultValue: 20, min: 0, step: 1, description: "Number of success states K <= N", validator: (v) => typeof v === "number" && v >= 0 && Number.isInteger(v) },
    { name: "draws", label: "Draws (n)", type: "integer", defaultValue: 10, min: 0, step: 1, description: "Number of draws without replacement n <= N", validator: (v) => typeof v === "number" && v >= 0 && Number.isInteger(v) },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const N = Math.max(1, Math.round(p.population ?? 50));
    const K = Math.min(N, Math.max(0, Math.round(p.successes ?? 20)));
    const n = Math.min(N, Math.max(0, Math.round(p.draws ?? 10)));
    const k = Math.round(x);
    if (Math.abs(x - k) > 1e-9) return 0;
    const lo = Math.max(0, n + K - N);
    const hi = Math.min(n, K);
    if (k < lo || k > hi) return 0;
    return Math.exp(logChoose(K, k) + logChoose(N - K, n - k) - logChoose(N, n));
  },
  cdf: (x, p) => {
    const N = Math.max(1, Math.round(p.population ?? 50));
    const K = Math.min(N, Math.max(0, Math.round(p.successes ?? 20)));
    const n = Math.min(N, Math.max(0, Math.round(p.draws ?? 10)));
    const kMax = Math.floor(x);
    const lo = Math.max(0, n + K - N);
    const hi = Math.min(n, K);
    if (kMax < lo) return 0;
    if (kMax >= hi) return 1;
    let sum = 0;
    for (let k = lo; k <= kMax; k++) {
      sum += Math.exp(logChoose(K, k) + logChoose(N - K, n - k) - logChoose(N, n));
    }
    return Math.min(1, sum);
  },
  mean: (p) => {
    const N = Math.max(1, Math.round(p.population ?? 50));
    const K = Math.min(N, Math.max(0, Math.round(p.successes ?? 20)));
    const n = Math.min(N, Math.max(0, Math.round(p.draws ?? 10)));
    return (n * K) / N;
  },
  variance: (p) => {
    const N = Math.max(1, Math.round(p.population ?? 50));
    const K = Math.min(N, Math.max(0, Math.round(p.successes ?? 20)));
    const n = Math.min(N, Math.max(0, Math.round(p.draws ?? 10)));
    if (N <= 1) return 0;
    return (n * K * (N - K) * (N - n)) / (N * N * (N - 1));
  },
  sample: (p, rng) => {
    let N = Math.max(1, Math.round(p.population ?? 50));
    let K = Math.min(N, Math.max(0, Math.round(p.successes ?? 20)));
    const n = Math.min(N, Math.max(0, Math.round(p.draws ?? 10)));
    let successes = 0;
    for (let i = 0; i < n; i++) {
      if (rng() < K / N) {
        successes++;
        K--;
      }
      N--;
    }
    return successes;
  },
};

export const DISCRETE_DISTRIBUTIONS: DistributionDefinition[] = [
  bernoulliDistribution,
  binomialDistribution,
  poissonDistribution,
  geometricDistribution,
  negativeBinomialDistribution,
  hypergeometricDistribution,
  discreteUniformDistribution,
  categoricalDistribution,
];
