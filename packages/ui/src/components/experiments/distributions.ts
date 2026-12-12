import type {
  DistributionType,
  DistributionParameter,
  DistributionDefinition,
} from "@quanteon/core";

function gamma(z: number): number {
  const g = 7;
  const p = [
    0.99999999999980993, 676.5203681218851, -1259.1392167224028,
    771.32342877765313, -176.61502916214059, 12.507343278686905,
    -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7,
  ];
  if (z < 0.5) {
    return Math.PI / (Math.sin(Math.PI * z) * gamma(1 - z));
  }
  const x = z - 1;
  let a = p[0];
  const t = x + g + 0.5;
  for (let i = 1; i < p.length; i++) {
    a += p[i] / (x + i);
  }
  return Math.sqrt(2 * Math.PI) * Math.pow(t, x + 0.5) * Math.exp(-t) * a;
}

export const DISTRIBUTION_DEFINITIONS: DistributionDefinition[] = [
  {
    type: "uniform",
    name: "Uniform",
    category: "continuous",
    description: "Uniform distribution over [min, max]",
    parameters: [
      {
        name: "min",
        label: "Min",
        type: "number",
        defaultValue: 0,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Lower bound",
      },
      {
        name: "max",
        label: "Max",
        type: "number",
        defaultValue: 1,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Upper bound",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => (p.min + p.max) / 2,
    variance: (p) => (p.max - p.min) ** 2 / 12,
    sample: (p, rng) => p.min + rng() * (p.max - p.min),
  },
  {
    type: "normal",
    name: "Normal",
    category: "continuous",
    description: "Normal (Gaussian) distribution",
    parameters: [
      {
        name: "mean",
        label: "Mean",
        type: "number",
        defaultValue: 0,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Mean (μ)",
      },
      {
        name: "std",
        label: "Std Dev",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 1e6,
        step: 0.1,
        description: "Standard deviation (σ)",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => p.mean,
    variance: (p) => p.std ** 2,
    sample: (p, rng) => {
      // Box-Muller transform
      const u1 = rng();
      const u2 = rng();
      const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
      return p.mean + p.std * z;
    },
  },
  {
    type: "exponential",
    name: "Exponential",
    category: "continuous",
    description: "Exponential distribution",
    parameters: [
      {
        name: "rate",
        label: "Rate (λ)",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 1e6,
        step: 0.1,
        description: "Rate parameter",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => 1 / p.rate,
    variance: (p) => 1 / p.rate ** 2,
    sample: (p, rng) => -Math.log(1 - rng()) / p.rate,
  },
  {
    type: "gamma",
    name: "Gamma",
    category: "continuous",
    description: "Gamma distribution",
    parameters: [
      {
        name: "shape",
        label: "Shape (k)",
        type: "positive",
        defaultValue: 2,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Shape parameter",
      },
      {
        name: "scale",
        label: "Scale (θ)",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Scale parameter",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => p.shape * p.scale,
    variance: (p) => p.shape * p.scale ** 2,
    sample: (p, rng) => {
      // Marsaglia & Tsang method for shape >= 1
      if (p.shape >= 1) {
        const d = p.shape - 1 / 3;
        const c = 1 / Math.sqrt(9 * d);
        let x: number, v: number, u: number;
        do {
          do {
            x = Math.sqrt(-2 * Math.log(rng())) * Math.cos(2 * Math.PI * rng());
            v = 1 + c * x;
          } while (v <= 0);
          v = v ** 3;
          u = rng();
        } while (
          u >= 1 - 0.0331 * x ** 4 &&
          Math.log(u) >= 0.5 * x ** 2 + d * (1 - v + Math.log(v))
        );
        return d * v * p.scale;
      }
      // For shape < 1, use rejection method
      const shape2 = p.shape + 1;
      let result: number;
      do {
        result = DISTRIBUTION_DEFINITIONS.find(
          (d) => d.type === "gamma",
        )!.sample({ ...p, shape: shape2 }, rng);
      } while (rng() > result ** (p.shape - 1));
      return result * p.scale;
    },
  },
  {
    type: "beta",
    name: "Beta",
    category: "continuous",
    description: "Beta distribution on [0, 1]",
    parameters: [
      {
        name: "alpha",
        label: "Alpha (α)",
        type: "positive",
        defaultValue: 2,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Alpha parameter",
      },
      {
        name: "beta",
        label: "Beta (β)",
        type: "positive",
        defaultValue: 2,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Beta parameter",
      },
    ],
    support: { min: 0, max: 1 },
    mean: (p) => p.alpha / (p.alpha + p.beta),
    variance: (p) =>
      (p.alpha * p.beta) / ((p.alpha + p.beta) ** 2 * (p.alpha + p.beta + 1)),
    sample: (p, rng) => {
      // Use gamma variates
      const g1 = DISTRIBUTION_DEFINITIONS.find(
        (d) => d.type === "gamma",
      )!.sample({ shape: p.alpha, scale: 1 }, rng);
      const g2 = DISTRIBUTION_DEFINITIONS.find(
        (d) => d.type === "gamma",
      )!.sample({ shape: p.beta, scale: 1 }, rng);
      return g1 / (g1 + g2);
    },
  },
  {
    type: "weibull",
    name: "Weibull",
    category: "continuous",
    description: "Weibull distribution",
    parameters: [
      {
        name: "shape",
        label: "Shape (k)",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Shape parameter",
      },
      {
        name: "scale",
        label: "Scale (λ)",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 100,
        step: 0.1,
        description: "Scale parameter",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => p.scale * gamma(1 + 1 / p.shape),
    variance: (p) =>
      p.scale ** 2 *
      (gamma(1 + 2 / p.shape) - gamma(1 + 1 / p.shape) ** 2),
    sample: (p, rng) => p.scale * (-Math.log(1 - rng())) ** (1 / p.shape),
  },
  {
    type: "lognormal",
    name: "Log-Normal",
    category: "continuous",
    description: "Log-normal distribution",
    parameters: [
      {
        name: "meanlog",
        label: "Mean (log)",
        type: "number",
        defaultValue: 0,
        min: -10,
        max: 10,
        step: 0.1,
        description: "Mean of log",
      },
      {
        name: "sdlog",
        label: "SD (log)",
        type: "positive",
        defaultValue: 1,
        min: 1e-6,
        max: 10,
        step: 0.1,
        description: "SD of log",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => Math.exp(p.meanlog + p.sdlog ** 2 / 2),
    variance: (p) =>
      (Math.exp(p.sdlog ** 2) - 1) * Math.exp(2 * p.meanlog + p.sdlog ** 2),
    sample: (p, rng) => {
      const u1 = rng();
      const u2 = rng();
      const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
      return Math.exp(p.meanlog + p.sdlog * z);
    },
  },
  {
    type: "triangular",
    name: "Triangular",
    category: "continuous",
    description: "Triangular distribution",
    parameters: [
      {
        name: "min",
        label: "Min",
        type: "number",
        defaultValue: 0,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Lower bound",
      },
      {
        name: "max",
        label: "Max",
        type: "number",
        defaultValue: 1,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Upper bound",
      },
      {
        name: "mode",
        label: "Mode",
        type: "number",
        defaultValue: 0.5,
        min: -1e6,
        max: 1e6,
        step: 0.1,
        description: "Mode",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => (p.min + p.max + p.mode) / 3,
    variance: (p) =>
      (p.min ** 2 +
        p.max ** 2 +
        p.mode ** 2 -
        p.min * p.max -
        p.min * p.mode -
        p.max * p.mode) /
      18,
    sample: (p, rng) => {
      const f = (p.mode - p.min) / (p.max - p.min);
      const u = rng();
      return u < f
        ? p.min + Math.sqrt(u * (p.max - p.min) * (p.mode - p.min))
        : p.max - Math.sqrt((1 - u) * (p.max - p.min) * (p.max - p.mode));
    },
  },
  {
    type: "chi-square",
    name: "Chi-Square",
    category: "continuous",
    description: "Chi-square distribution",
    parameters: [
      {
        name: "df",
        label: "Degrees of Freedom",
        type: "positive",
        defaultValue: 1,
        min: 1,
        max: 1000,
        step: 1,
        description: "Degrees of freedom",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => p.df,
    variance: (p) => 2 * p.df,
    sample: (p, rng) => {
      // Chi-square is gamma(df/2, 2)
      return DISTRIBUTION_DEFINITIONS.find((d) => d.type === "gamma")!.sample(
        { shape: p.df / 2, scale: 2 },
        rng,
      );
    },
  },
  {
    type: "student-t",
    name: "Student's t",
    category: "continuous",
    description: "Student's t-distribution",
    parameters: [
      {
        name: "df",
        label: "Degrees of Freedom",
        type: "positive",
        defaultValue: 10,
        min: 1,
        max: 1000,
        step: 1,
        description: "Degrees of freedom",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => (p.df > 1 ? 0 : NaN),
    variance: (p) => (p.df > 2 ? p.df / (p.df - 2) : NaN),
    sample: (p, rng) => {
      // t = Z / sqrt(V/df) where Z ~ N(0,1), V ~ Chi-square(df)
      const u1 = rng();
      const u2 = rng();
      const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
      const v = DISTRIBUTION_DEFINITIONS.find(
        (d) => d.type === "chi-square",
      )!.sample({ df: p.df }, rng);
      return z / Math.sqrt(v / p.df);
    },
  },
  {
    type: "f-distribution",
    name: "F-Distribution",
    category: "continuous",
    description: "F-distribution",
    parameters: [
      {
        name: "df1",
        label: "Numerator DF",
        type: "positive",
        defaultValue: 5,
        min: 1,
        max: 1000,
        step: 1,
        description: "Numerator degrees of freedom",
      },
      {
        name: "df2",
        label: "Denominator DF",
        type: "positive",
        defaultValue: 10,
        min: 1,
        max: 1000,
        step: 1,
        description: "Denominator degrees of freedom",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => (p.df2 > 2 ? p.df2 / (p.df2 - 2) : NaN),
    variance: (p) =>
      p.df2 > 4
        ? (2 * p.df2 ** 2 * (p.df1 + p.df2 - 2)) /
          (p.df1 * (p.df2 - 2) ** 2 * (p.df2 - 4))
        : NaN,
    sample: (p, rng) => {
      // F = (U1/df1) / (U2/df2) where U1 ~ Chi-square(df1), U2 ~ Chi-square(df2)
      const u1 = DISTRIBUTION_DEFINITIONS.find(
        (d) => d.type === "chi-square",
      )!.sample({ df: p.df1 }, rng);
      const u2 = DISTRIBUTION_DEFINITIONS.find(
        (d) => d.type === "chi-square",
      )!.sample({ df: p.df2 }, rng);
      return u1 / p.df1 / (u2 / p.df2);
    },
  },
  {
    type: "bernoulli",
    name: "Bernoulli",
    category: "discrete",
    description: "Bernoulli distribution (single trial)",
    parameters: [
      {
        name: "p",
        label: "Probability",
        type: "probability",
        defaultValue: 0.5,
        min: 0,
        max: 1,
        step: 0.01,
        description: "Success probability",
      },
    ],
    support: { min: 0, max: 1 },
    mean: (p) => p.p,
    variance: (p) => p.p * (1 - p.p),
    sample: (p, rng) => (rng() < p.p ? 1 : 0),
  },
  {
    type: "binomial",
    name: "Binomial",
    category: "discrete",
    description: "Binomial distribution",
    parameters: [
      {
        name: "n",
        label: "Trials (n)",
        type: "integer",
        defaultValue: 10,
        min: 1,
        max: 10000,
        step: 1,
        description: "Number of trials",
      },
      {
        name: "p",
        label: "Probability",
        type: "probability",
        defaultValue: 0.5,
        min: 0,
        max: 1,
        step: 0.01,
        description: "Success probability",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => p.n * p.p,
    variance: (p) => p.n * p.p * (1 - p.p),
    sample: (p, rng) => {
      let count = 0;
      for (let i = 0; i < p.n; i++) {
        if (rng() < p.p) count++;
      }
      return count;
    },
  },
  {
    type: "poisson",
    name: "Poisson",
    category: "discrete",
    description: "Poisson distribution",
    parameters: [
      {
        name: "lambda",
        label: "Rate (λ)",
        type: "positive",
        defaultValue: 5,
        min: 1e-6,
        max: 1000,
        step: 0.1,
        description: "Rate parameter",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => p.lambda,
    variance: (p) => p.lambda,
    sample: (p, rng) => {
      // Knuth's algorithm
      const L = Math.exp(-p.lambda);
      let k = 0;
      let prod = 1;
      do {
        k++;
        prod *= rng();
      } while (prod > L);
      return k - 1;
    },
  },
  {
    type: "geometric",
    name: "Geometric",
    category: "discrete",
    description: "Geometric distribution (number of failures before success)",
    parameters: [
      {
        name: "p",
        label: "Probability",
        type: "probability",
        defaultValue: 0.5,
        min: 0,
        max: 1,
        step: 0.01,
        description: "Success probability",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => (1 - p.p) / p.p,
    variance: (p) => (1 - p.p) / p.p ** 2,
    sample: (p, rng) => Math.floor(Math.log(1 - rng()) / Math.log(1 - p.p)),
  },
  {
    type: "negative-binomial",
    name: "Negative Binomial",
    category: "discrete",
    description: "Negative binomial distribution",
    parameters: [
      {
        name: "r",
        label: "Successes (r)",
        type: "positive",
        defaultValue: 5,
        min: 1e-6,
        max: 1000,
        step: 0.1,
        description: "Number of successes",
      },
      {
        name: "p",
        label: "Probability",
        type: "probability",
        defaultValue: 0.5,
        min: 0,
        max: 1,
        step: 0.01,
        description: "Success probability",
      },
    ],
    support: { min: 0, max: "+inf" },
    mean: (p) => (p.r * (1 - p.p)) / p.p,
    variance: (p) => (p.r * (1 - p.p)) / p.p ** 2,
    sample: (p, rng) => {
      // Sum of r geometric distributions
      let count = 0;
      for (let i = 0; i < p.r; i++) {
        count += Math.floor(Math.log(1 - rng()) / Math.log(1 - p.p));
      }
      return count;
    },
  },
  {
    type: "discrete-uniform",
    name: "Discrete Uniform",
    category: "discrete",
    description: "Discrete uniform distribution",
    parameters: [
      {
        name: "min",
        label: "Min",
        type: "integer",
        defaultValue: 0,
        min: -10000,
        max: 10000,
        step: 1,
        description: "Lower bound",
      },
      {
        name: "max",
        label: "Max",
        type: "integer",
        defaultValue: 10,
        min: -10000,
        max: 10000,
        step: 1,
        description: "Upper bound",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => (p.min + p.max) / 2,
    variance: (p) => ((p.max - p.min + 1) ** 2 - 1) / 12,
    sample: (p, rng) => Math.floor(rng() * (p.max - p.min + 1)) + p.min,
  },
  {
    type: "categorical",
    name: "Categorical",
    category: "discrete",
    description: "Categorical distribution",
    parameters: [
      {
        name: "probabilities",
        label: "Probabilities",
        type: "array",
        defaultValue: [0.5, 0.5],
        min: 0,
        max: 1,
        step: 0.01,
        description: "Category probabilities (comma-separated)",
      },
    ],
    support: { min: "-inf", max: "+inf" },
    mean: (p) => {
      const probs = Array.isArray(p.probabilities)
        ? p.probabilities
        : [0.5, 0.5];
      return probs.reduce((sum, p, i) => sum + p * i, 0);
    },
    variance: (p) => {
      const probs = Array.isArray(p.probabilities)
        ? p.probabilities
        : [0.5, 0.5];
      const mean = probs.reduce((sum, p, i) => sum + p * i, 0);
      return probs.reduce((sum, p, i) => sum + p * (i - mean) ** 2, 0);
    },
    sample: (p, rng) => {
      const probs = Array.isArray(p.probabilities)
        ? p.probabilities
        : [0.5, 0.5];
      let cumsum = 0;
      const u = rng();
      for (let i = 0; i < probs.length; i++) {
        cumsum += probs[i];
        if (u <= cumsum) return i;
      }
      return probs.length - 1;
    },
  },
];

export const DEFAULT_DISTRIBUTIONS = DISTRIBUTION_DEFINITIONS.map(
  (d) => d.type,
) as DistributionType[];

export const DISTRIBUTION_OPTIONS = DEFAULT_DISTRIBUTIONS.map((type) => {
  const def = DISTRIBUTION_DEFINITIONS.find((d) => d.type === type);
  return { value: type, label: def?.name || type };
});
