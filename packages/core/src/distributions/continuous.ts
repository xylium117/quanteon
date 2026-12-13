/**
 * Continuous Probability Distributions
 */

import {
  logGamma,
  gamma,
  logBeta,
  normalCDF,
  normalQuantile,
  lowerIncompleteGamma,
  incompleteBeta,
} from "./mathUtils";
import { boxMuller, generateNormalBatch } from "../random/rng";
import type { DistributionDefinition } from "../types";

/**
 * Marsaglia and Tsang method for Gamma(shape, scale)
 */
export function sampleGamma(
  shape: number,
  scale: number,
  rng: () => number,
): number {
  if (shape < 1) {
    // Johnk's generator or Ahrens & Dieter: Gamma(shape) = Gamma(shape+1) * U^(1/shape)
    const u = rng();
    return sampleGamma(shape + 1, scale, rng) * Math.pow(u, 1 / shape);
  }

  const d = shape - 1 / 3;
  const c = 1 / Math.sqrt(9 * d);

  while (true) {
    const [z] = boxMuller(rng);
    const v = 1 + c * z;
    if (v <= 0) continue;

    const v3 = v * v * v;
    const u = rng();

    if (u < 1 - 0.0331 * z * z * z * z) {
      return d * v3 * scale;
    }
    if (Math.log(u) < 0.5 * z * z + d * (1 - v3 + Math.log(v3))) {
      return d * v3 * scale;
    }
  }
}

export function sampleChiSquare(df: number, rng: () => number): number {
  return sampleGamma(df / 2, 2, rng);
}

export function sampleBeta(
  alpha: number,
  beta: number,
  rng: () => number,
): number {
  const x = sampleGamma(alpha, 1, rng);
  const y = sampleGamma(beta, 1, rng);
  if (x + y === 0) return 0.5;
  return x / (x + y);
}

// 1. Uniform Distribution
export const uniformDistribution: DistributionDefinition = {
  type: "uniform",
  name: "Uniform",
  category: "continuous",
  description:
    "Models equally likely outcomes over a continuous interval [a, b].",
  parameters: [
    {
      name: "min",
      label: "Minimum (a)",
      type: "number",
      defaultValue: 0,
      description: "Lower bound of the distribution",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
    {
      name: "max",
      label: "Maximum (b)",
      type: "number",
      defaultValue: 1,
      description: "Upper bound of the distribution (must be > min)",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const { min = 0, max = 1 } = p;
    if (max <= min) return 0;
    return x >= min && x <= max ? 1 / (max - min) : 0;
  },
  cdf: (x, p) => {
    const { min = 0, max = 1 } = p;
    if (max <= min) return 0;
    if (x < min) return 0;
    if (x > max) return 1;
    return (x - min) / (max - min);
  },
  mean: (p) => ((p.min ?? 0) + (p.max ?? 1)) / 2,
  variance: (p) => {
    const range = (p.max ?? 1) - (p.min ?? 0);
    return (range * range) / 12;
  },
  sample: (p, rng) => {
    const min = p.min ?? 0;
    const max = p.max ?? 1;
    return min + rng() * (max - min);
  },
  sampleBatch: (p, n, rng) => {
    const min = p.min ?? 0;
    const max = p.max ?? 1;
    const range = max - min;
    const out = new Float64Array(n);
    for (let i = 0; i < n; i++) {
      out[i] = min + rng() * range;
    }
    return out;
  },
};

// 2. Normal (Gaussian) Distribution
export const normalDistribution: DistributionDefinition = {
  type: "normal",
  name: "Normal (Gaussian)",
  category: "continuous",
  description:
    "Fundamental bell-shaped distribution governed by the Central Limit Theorem.",
  parameters: [
    {
      name: "mean",
      label: "Mean (μ)",
      type: "number",
      defaultValue: 0,
      step: 0.1,
      description: "Center/location parameter",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
    {
      name: "stdDev",
      label: "Std Dev (σ)",
      type: "positive",
      defaultValue: 1,
      step: 0.01,
      min: 1e-6,
      description: "Scale/dispersion parameter (must be > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const mu = p.mean ?? 0;
    const sigma = Math.max(1e-6, p.stdDev ?? 1);
    const z = (x - mu) / sigma;
    return (1 / (sigma * Math.sqrt(2 * Math.PI))) * Math.exp(-0.5 * z * z);
  },
  cdf: (x, p) => {
    const mu = p.mean ?? 0;
    const sigma = Math.max(1e-6, p.stdDev ?? 1);
    return normalCDF((x - mu) / sigma);
  },
  mean: (p) => p.mean ?? 0,
  variance: (p) => {
    const s = p.stdDev ?? 1;
    return s * s;
  },
  sample: (p, rng) => {
    const mu = p.mean ?? 0;
    const sigma = p.stdDev ?? 1;
    const [z] = boxMuller(rng);
    return mu + sigma * z;
  },
  sampleBatch: (p, n, rng) => {
    const mu = p.mean ?? 0;
    const sigma = p.stdDev ?? 1;
    const z = generateNormalBatch(rng, n);
    // Scale and shift in-place
    for (let i = 0; i < n; i++) {
      z[i]! = mu + sigma * z[i]!;
    }
    return z;
  },
};

// 3. Exponential Distribution
export const exponentialDistribution: DistributionDefinition = {
  type: "exponential",
  name: "Exponential",
  category: "continuous",
  description:
    "Models memoryless waiting times between Poisson point process events.",
  parameters: [
    {
      name: "rate",
      label: "Rate (λ)",
      type: "positive",
      defaultValue: 1,
      step: 0.01,
      min: 1e-6,
      description: "Event rate parameter (must be > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const lambda = p.rate ?? 1;
    if (x < 0 || lambda <= 0) return 0;
    return lambda * Math.exp(-lambda * x);
  },
  cdf: (x, p) => {
    const lambda = p.rate ?? 1;
    if (x < 0) return 0;
    return 1 - Math.exp(-lambda * x);
  },
  mean: (p) => 1 / (p.rate ?? 1),
  variance: (p) => {
    const lambda = p.rate ?? 1;
    return 1 / (lambda * lambda);
  },
  sample: (p, rng) => {
    const lambda = p.rate ?? 1;
    const u = Math.max(1e-12, rng());
    return -Math.log(u) / lambda;
  },
};

// 4. Gamma Distribution
export const gammaDistribution: DistributionDefinition = {
  type: "gamma",
  name: "Gamma",
  category: "continuous",
  description:
    "Flexible positive continuous distribution generalising exponential and chi-square.",
  parameters: [
    {
      name: "shape",
      label: "Shape (k / α)",
      type: "positive",
      defaultValue: 2,
      step: 0.1,
      min: 1e-4,
      description: "Shape parameter (k > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
    {
      name: "scale",
      label: "Scale (θ)",
      type: "positive",
      defaultValue: 2,
      step: 0.1,
      min: 1e-4,
      description: "Scale parameter (θ > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const k = p.shape ?? 2;
    const theta = p.scale ?? 2;
    if (x <= 0 || k <= 0 || theta <= 0) return 0;
    return Math.exp(
      (k - 1) * Math.log(x) - x / theta - k * Math.log(theta) - logGamma(k),
    );
  },
  cdf: (x, p) => {
    const k = p.shape ?? 2;
    const theta = p.scale ?? 2;
    if (x <= 0) return 0;
    return lowerIncompleteGamma(k, x / theta);
  },
  mean: (p) => (p.shape ?? 2) * (p.scale ?? 2),
  variance: (p) => {
    const k = p.shape ?? 2;
    const theta = p.scale ?? 2;
    return k * theta * theta;
  },
  sample: (p, rng) => sampleGamma(p.shape ?? 2, p.scale ?? 2, rng),
};

// 5. Beta Distribution
export const betaDistribution: DistributionDefinition = {
  type: "beta",
  name: "Beta",
  category: "continuous",
  description:
    "Defined on the interval [0, 1]; fundamental conjugate prior for binomial models.",
  parameters: [
    {
      name: "alpha",
      label: "Alpha (α)",
      type: "positive",
      defaultValue: 2,
      step: 0.1,
      min: 1e-4,
      description: "First shape parameter (α > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
    {
      name: "beta",
      label: "Beta (β)",
      type: "positive",
      defaultValue: 5,
      step: 0.1,
      min: 1e-4,
      description: "Second shape parameter (β > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: 1 },
  pdf: (x, p) => {
    const a = p.alpha ?? 2;
    const b = p.beta ?? 5;
    if (x <= 0 || x >= 1 || a <= 0 || b <= 0) return 0;
    return Math.exp(
      (a - 1) * Math.log(x) + (b - 1) * Math.log(1 - x) - logBeta(a, b),
    );
  },
  cdf: (x, p) => {
    const a = p.alpha ?? 2;
    const b = p.beta ?? 5;
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    return incompleteBeta(x, a, b);
  },
  mean: (p) => {
    const a = p.alpha ?? 2;
    const b = p.beta ?? 5;
    return a / (a + b);
  },
  variance: (p) => {
    const a = p.alpha ?? 2;
    const b = p.beta ?? 5;
    const sum = a + b;
    return (a * b) / (sum * sum * (sum + 1));
  },
  sample: (p, rng) => sampleBeta(p.alpha ?? 2, p.beta ?? 5, rng),
};

// 6. Weibull Distribution
export const weibullDistribution: DistributionDefinition = {
  type: "weibull",
  name: "Weibull",
  category: "continuous",
  description:
    "Extensively used in reliability engineering, fatigue analysis, and life data modeling.",
  parameters: [
    {
      name: "shape",
      label: "Shape (k)",
      type: "positive",
      defaultValue: 1.5,
      min: 1e-4,
      description: "Shape parameter (k > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
    {
      name: "scale",
      label: "Scale (λ)",
      type: "positive",
      defaultValue: 1,
      step: 0.1,
      min: 1e-4,
      description: "Scale parameter (λ > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const k = p.shape ?? 1.5;
    const lambda = p.scale ?? 1;
    if (x < 0 || k <= 0 || lambda <= 0) return 0;
    const z = x / lambda;
    return (k / lambda) * Math.pow(z, k - 1) * Math.exp(-Math.pow(z, k));
  },
  cdf: (x, p) => {
    const k = p.shape ?? 1.5;
    const lambda = p.scale ?? 1;
    if (x <= 0) return 0;
    return 1 - Math.exp(-Math.pow(x / lambda, k));
  },
  mean: (p) => {
    const k = p.shape ?? 1.5;
    const lambda = p.scale ?? 1;
    return lambda * gamma(1 + 1 / k);
  },
  variance: (p) => {
    const k = p.shape ?? 1.5;
    const lambda = p.scale ?? 1;
    const g1 = gamma(1 + 1 / k);
    const g2 = gamma(1 + 2 / k);
    return lambda * lambda * (g2 - g1 * g1);
  },
  sample: (p, rng) => {
    const k = p.shape ?? 1.5;
    const lambda = p.scale ?? 1;
    const u = Math.max(1e-12, rng());
    return lambda * Math.pow(-Math.log(u), 1 / k);
  },
};

// 7. Log-normal Distribution
export const lognormalDistribution: DistributionDefinition = {
  type: "lognormal",
  name: "Log-normal",
  category: "continuous",
  description:
    "Distribution of a variable whose logarithm is normally distributed.",
  parameters: [
    {
      name: "mean",
      label: "Log-Mean (μ)",
      type: "number",
      defaultValue: 0,
      step: 0.1,
      description: "Mean of the natural logarithm of the variable",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
    {
      name: "stdDev",
      label: "Log-StdDev (σ)",
      type: "positive",
      defaultValue: 0.5,
      min: 1e-4,
      description: "Standard deviation of natural logarithm (σ > 0)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const mu = p.mean ?? 0;
    const sigma = Math.max(1e-6, p.stdDev ?? 0.5);
    if (x <= 0) return 0;
    const z = (Math.log(x) - mu) / sigma;
    return (1 / (x * sigma * Math.sqrt(2 * Math.PI))) * Math.exp(-0.5 * z * z);
  },
  cdf: (x, p) => {
    const mu = p.mean ?? 0;
    const sigma = Math.max(1e-6, p.stdDev ?? 0.5);
    if (x <= 0) return 0;
    return normalCDF((Math.log(x) - mu) / sigma);
  },
  mean: (p) => {
    const mu = p.mean ?? 0;
    const s = p.stdDev ?? 0.5;
    return Math.exp(mu + 0.5 * s * s);
  },
  variance: (p) => {
    const mu = p.mean ?? 0;
    const s = p.stdDev ?? 0.5;
    const s2 = s * s;
    return (Math.exp(s2) - 1) * Math.exp(2 * mu + s2);
  },
  sample: (p, rng) => {
    const mu = p.mean ?? 0;
    const sigma = p.stdDev ?? 0.5;
    const [z] = boxMuller(rng);
    return Math.exp(mu + sigma * z);
  },
};

// 8. Triangular Distribution
export const triangularDistribution: DistributionDefinition = {
  type: "triangular",
  name: "Triangular",
  category: "continuous",
  description:
    "Defined by lower limit (a), upper limit (b), and mode (c). Popular in project risk/PERT.",
  parameters: [
    {
      name: "min",
      label: "Minimum (a)",
      type: "number",
      defaultValue: 0,
      step: 0.1,
      description: "Lower limit",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
    {
      name: "mode",
      label: "Mode (c)",
      type: "number",
      defaultValue: 5,
      step: 0.1,
      description: "Most likely peak value (a <= c <= b)",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
    {
      name: "max",
      label: "Maximum (b)",
      type: "number",
      defaultValue: 10,
      step: 0.1,
      description: "Upper limit (b >= c)",
      validator: (v) => typeof v === "number" && !isNaN(v),
    },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const a = p.min ?? 0;
    const c = p.mode ?? 5;
    const b = p.max ?? 10;
    if (b <= a || c < a || c > b) return 0;
    if (x < a || x > b) return 0;
    if (x <= c && c > a) {
      return (2 * (x - a)) / ((b - a) * (c - a));
    }
    if (x > c && b > c) {
      return (2 * (b - x)) / ((b - a) * (b - c));
    }
    return 2 / (b - a);
  },
  cdf: (x, p) => {
    const a = p.min ?? 0;
    const c = p.mode ?? 5;
    const b = p.max ?? 10;
    if (x <= a) return 0;
    if (x >= b) return 1;
    if (x <= c) {
      return ((x - a) * (x - a)) / ((b - a) * (c - a));
    }
    return 1 - ((b - x) * (b - x)) / ((b - a) * (b - c));
  },
  mean: (p) => {
    const a = p.min ?? 0;
    const c = p.mode ?? 5;
    const b = p.max ?? 10;
    return (a + b + c) / 3;
  },
  variance: (p) => {
    const a = p.min ?? 0;
    const c = p.mode ?? 5;
    const b = p.max ?? 10;
    return (a * a + b * b + c * c - a * b - a * c - b * c) / 18;
  },
  sample: (p, rng) => {
    const a = p.min ?? 0;
    const c = p.mode ?? 5;
    const b = p.max ?? 10;
    const u = rng();
    const fc = (c - a) / (b - a);
    if (u < fc) {
      return a + Math.sqrt(u * (b - a) * (c - a));
    }
    return b - Math.sqrt((1 - u) * (b - a) * (b - c));
  },
};

// 9. Chi-Square Distribution
export const chiSquareDistribution: DistributionDefinition = {
  type: "chi-square",
  name: "Chi-Square (χ²)",
  category: "continuous",
  description:
    "Sum of squared standard normal variates; fundamental in hypothesis testing.",
  parameters: [
    {
      name: "df",
      label: "Degrees of Freedom (k)",
      type: "positive",
      defaultValue: 4,
      step: 1,
      min: 1,
      description: "Degrees of freedom (k >= 1)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const k = p.df ?? 4;
    if (x <= 0 || k <= 0) return 0;
    const halfK = k / 2;
    return Math.exp(
      (halfK - 1) * Math.log(x) - x / 2 - halfK * Math.log(2) - logGamma(halfK),
    );
  },
  cdf: (x, p) => {
    const k = p.df ?? 4;
    if (x <= 0) return 0;
    return lowerIncompleteGamma(k / 2, x / 2);
  },
  mean: (p) => p.df ?? 4,
  variance: (p) => 2 * (p.df ?? 4),
  sample: (p, rng) => sampleChiSquare(p.df ?? 4, rng),
};

// 10. Student's t Distribution
export const studentTDistribution: DistributionDefinition = {
  type: "student-t",
  name: "Student's t",
  category: "continuous",
  description:
    "Symmetric, heavier-tailed distribution for small-sample inference.",
  parameters: [
    {
      name: "df",
      label: "Degrees of Freedom (ν)",
      type: "positive",
      defaultValue: 5,
      step: 1,
      min: 1,
      description: "Degrees of freedom (ν >= 1)",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const nu = p.df ?? 5;
    const logCoeff =
      logGamma((nu + 1) / 2) - logGamma(nu / 2) - 0.5 * Math.log(nu * Math.PI);
    return Math.exp(logCoeff - ((nu + 1) / 2) * Math.log(1 + (x * x) / nu));
  },
  cdf: (x, p) => {
    const nu = p.df ?? 5;
    const t2 = x * x;
    const ib = incompleteBeta(nu / (nu + t2), nu / 2, 0.5);
    return x >= 0 ? 1 - 0.5 * ib : 0.5 * ib;
  },
  mean: (p) => ((p.df ?? 5) > 1 ? 0 : NaN),
  variance: (p) => {
    const nu = p.df ?? 5;
    if (nu > 2) return nu / (nu - 2);
    if (nu > 1) return Infinity;
    return NaN;
  },
  sample: (p, rng) => {
    const nu = p.df ?? 5;
    const [z] = boxMuller(rng);
    const v = sampleChiSquare(nu, rng);
    return z / Math.sqrt(v / nu);
  },
};

// 11. F-Distribution
export const fDistribution: DistributionDefinition = {
  type: "f-distribution",
  name: "F-Distribution",
  category: "continuous",
  description:
    "Ratio of two scaled chi-square variables; key to ANOVA and variance ratio tests.",
  parameters: [
    {
      name: "d1",
      label: "Numerator df (d₁)",
      type: "positive",
      defaultValue: 5,
      step: 1,
      min: 1,
      description: "Degrees of freedom in numerator",
      validator: (v) => typeof v === "number" && v > 0,
    },
    {
      name: "d2",
      label: "Denominator df (d₂)",
      type: "positive",
      defaultValue: 10,
      step: 1,
      min: 1,
      description: "Degrees of freedom in denominator",
      validator: (v) => typeof v === "number" && v > 0,
    },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const d1 = p.d1 ?? 5;
    const d2 = p.d2 ?? 10;
    if (x <= 0 || d1 <= 0 || d2 <= 0) return 0;
    const half1 = d1 / 2;
    const half2 = d2 / 2;
    const logNum =
      half1 * Math.log(d1) + half2 * Math.log(d2) + (half1 - 1) * Math.log(x);
    const logDen =
      logBeta(half1, half2) + (half1 + half2) * Math.log(d1 * x + d2);
    return Math.exp(logNum - logDen);
  },
  cdf: (x, p) => {
    const d1 = p.d1 ?? 5;
    const d2 = p.d2 ?? 10;
    if (x <= 0) return 0;
    const u = (d1 * x) / (d1 * x + d2);
    return incompleteBeta(u, d1 / 2, d2 / 2);
  },
  mean: (p) => {
    const d2 = p.d2 ?? 10;
    return d2 > 2 ? d2 / (d2 - 2) : NaN;
  },
  variance: (p) => {
    const d1 = p.d1 ?? 5;
    const d2 = p.d2 ?? 10;
    if (d2 <= 4) return NaN;
    return (
      (2 * d2 * d2 * (d1 + d2 - 2)) / (d1 * Math.pow(d2 - 2, 2) * (d2 - 4))
    );
  },
  sample: (p, rng) => {
    const d1 = p.d1 ?? 5;
    const d2 = p.d2 ?? 10;
    const x = sampleChiSquare(d1, rng);
    const y = sampleChiSquare(d2, rng);
    return x / d1 / (y / d2);
  },
};

export const cauchyDistribution: DistributionDefinition = {
  type: "cauchy",
  name: "Cauchy",
  category: "continuous",
  description: "Heavy-tailed Lorentz distribution with undefined mean and variance.",
  parameters: [
    { name: "location", label: "Location (x₀)", type: "number", defaultValue: 0, step: 0.1, description: "Median / peak location parameter" },
    { name: "scale", label: "Scale (γ)", type: "positive", defaultValue: 1, min: 0.001, step: 0.1, description: "Half-width at half-maximum (> 0)", validator: (v) => typeof v === "number" && v > 0 },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const x0 = p.location ?? 0;
    const g = p.scale ?? 1;
    const z = (x - x0) / g;
    return 1 / (Math.PI * g * (1 + z * z));
  },
  cdf: (x, p) => {
    const x0 = p.location ?? 0;
    const g = p.scale ?? 1;
    return 0.5 + Math.atan((x - x0) / g) / Math.PI;
  },
  mean: () => Number.NaN,
  variance: () => Number.NaN,
  sample: (p, rng) => {
    const x0 = p.location ?? 0;
    const g = p.scale ?? 1;
    const u = Math.min(1 - 1e-12, Math.max(1e-12, rng()));
    return x0 + g * Math.tan(Math.PI * (u - 0.5));
  },
};

export const laplaceDistribution: DistributionDefinition = {
  type: "laplace",
  name: "Laplace",
  category: "continuous",
  description: "Double exponential distribution with sharper peak and heavier tails than Normal.",
  parameters: [
    { name: "location", label: "Location (μ)", type: "number", defaultValue: 0, step: 0.1, description: "Mean and median location parameter" },
    { name: "scale", label: "Scale (b)", type: "positive", defaultValue: 1, min: 0.001, step: 0.1, description: "Diversity / scale parameter (> 0)", validator: (v) => typeof v === "number" && v > 0 },
  ],
  support: { min: "-inf", max: "+inf" },
  pdf: (x, p) => {
    const mu = p.location ?? 0;
    const b = p.scale ?? 1;
    return Math.exp(-Math.abs(x - mu) / b) / (2 * b);
  },
  cdf: (x, p) => {
    const mu = p.location ?? 0;
    const b = p.scale ?? 1;
    return x < mu ? 0.5 * Math.exp((x - mu) / b) : 1 - 0.5 * Math.exp(-(x - mu) / b);
  },
  mean: (p) => p.location ?? 0,
  variance: (p) => {
    const b = p.scale ?? 1;
    return 2 * b * b;
  },
  sample: (p, rng) => {
    const mu = p.location ?? 0;
    const b = p.scale ?? 1;
    const u = rng() - 0.5;
    const sign = u < 0 ? -1 : 1;
    return mu - b * sign * Math.log(Math.max(1e-15, 1 - 2 * Math.abs(u)));
  },
};

export const paretoDistribution: DistributionDefinition = {
  type: "pareto",
  name: "Pareto",
  category: "continuous",
  description: "Power-law heavy-tailed distribution modeling wealth, extremes, and tail losses.",
  parameters: [
    { name: "scale", label: "Scale (xₘ)", type: "positive", defaultValue: 1, min: 0.001, step: 0.1, description: "Minimum possible value (> 0)", validator: (v) => typeof v === "number" && v > 0 },
    { name: "shape", label: "Shape (α)", type: "positive", defaultValue: 3, min: 0.01, step: 0.1, description: "Tail index (> 0)", validator: (v) => typeof v === "number" && v > 0 },
  ],
  support: { min: 0, max: "+inf" },
  pdf: (x, p) => {
    const xm = p.scale ?? 1;
    const a = p.shape ?? 3;
    if (x < xm) return 0;
    return (a * Math.pow(xm, a)) / Math.pow(x, a + 1);
  },
  cdf: (x, p) => {
    const xm = p.scale ?? 1;
    const a = p.shape ?? 3;
    if (x < xm) return 0;
    return 1 - Math.pow(xm / x, a);
  },
  mean: (p) => {
    const xm = p.scale ?? 1;
    const a = p.shape ?? 3;
    return a > 1 ? (a * xm) / (a - 1) : Number.POSITIVE_INFINITY;
  },
  variance: (p) => {
    const xm = p.scale ?? 1;
    const a = p.shape ?? 3;
    return a > 2 ? (xm * xm * a) / ((a - 1) * (a - 1) * (a - 2)) : Number.POSITIVE_INFINITY;
  },
  sample: (p, rng) => {
    const xm = p.scale ?? 1;
    const a = p.shape ?? 3;
    const u = Math.max(1e-15, 1 - rng());
    return xm / Math.pow(u, 1 / a);
  },
};

export const CONTINUOUS_DISTRIBUTIONS: DistributionDefinition[] = [
  uniformDistribution,
  normalDistribution,
  exponentialDistribution,
  gammaDistribution,
  betaDistribution,
  weibullDistribution,
  lognormalDistribution,
  triangularDistribution,
  chiSquareDistribution,
  studentTDistribution,
  fDistribution,
  cauchyDistribution,
  laplaceDistribution,
  paretoDistribution,
];
