/**
 * Distribution Registry and Utility Functions
 */

import { CONTINUOUS_DISTRIBUTIONS } from './continuous';
import { DISCRETE_DISTRIBUTIONS } from './discrete';
import type { DistributionDefinition, DistributionType } from '../types';

export const ALL_DISTRIBUTIONS: DistributionDefinition[] = [
  ...CONTINUOUS_DISTRIBUTIONS,
  ...DISCRETE_DISTRIBUTIONS,
];

import { assertKnownParams } from './validation';
export { assertKnownParams };

function wrapWithParamValidation(dist: DistributionDefinition): DistributionDefinition {
  const allowed = dist.parameters.map((p) => p.name);
  return {
    ...dist,
    sample: (params, rng) => {
      assertKnownParams(dist.type, params, allowed);
      return dist.sample(params, rng);
    },
    pdf: dist.pdf
      ? (x, params) => {
          assertKnownParams(dist.type, params, allowed);
          return dist.pdf!(x, params);
        }
      : undefined,
    cdf: dist.cdf
      ? (x, params) => {
          assertKnownParams(dist.type, params, allowed);
          return dist.cdf!(x, params);
        }
      : undefined,
    quantile: dist.quantile
      ? (p, params) => {
          assertKnownParams(dist.type, params, allowed);
          return dist.quantile!(p, params);
        }
      : undefined,
  };
}

const DISTRIBUTION_MAP = new Map<DistributionType, DistributionDefinition>(
  ALL_DISTRIBUTIONS.map((d) => [d.type, wrapWithParamValidation(d)])
);

export function getDistribution(type: DistributionType): DistributionDefinition {
  const dist = DISTRIBUTION_MAP.get(type);
  if (!dist) {
    throw new Error(`Unknown distribution type: ${type}`);
  }
  return dist;
}

export function getAllDistributions(): DistributionDefinition[] {
  return ALL_DISTRIBUTIONS;
}

export function getDistributionsByCategory(category: 'continuous' | 'discrete'): DistributionDefinition[] {
  return ALL_DISTRIBUTIONS.filter((d) => d.category === category);
}

/**
 * Validates distribution parameters and returns error message or null if valid
 */
export function validateDistributionParameters(
  type: DistributionType,
  params: Record<string, number>
): string | null {
  const dist = DISTRIBUTION_MAP.get(type);
  if (!dist) return `Unknown distribution type: ${type}`;

  for (const p of dist.parameters) {
    const val = params[p.name] ?? p.defaultValue;
    if (typeof val !== 'number' || isNaN(val)) {
      return `Parameter ${p.label} must be a valid number`;
    }
    if (p.validator && !p.validator(val)) {
      return `Invalid value for ${p.label}: ${val}`;
    }
    if (p.min !== undefined && val < p.min) {
      return `${p.label} cannot be less than ${p.min}`;
    }
    if (p.max !== undefined && val > p.max) {
      return `${p.label} cannot be greater than ${p.max}`;
    }
  }

  // Inter-parameter relationship validations
  if (type === 'uniform') {
    const min = params.min ?? 0;
    const max = params.max ?? 1;
    if (min >= max) return 'Uniform minimum (a) must be strictly less than maximum (b)';
  } else if (type === 'triangular') {
    const a = params.min ?? 0;
    const c = params.mode ?? 5;
    const b = params.max ?? 10;
    if (a >= b) return 'Triangular minimum (a) must be strictly less than maximum (b)';
    if (c < a || c > b) return 'Triangular mode (c) must be within [min, max]';
  } else if (type === 'discrete-uniform') {
    const a = params.min ?? 1;
    const b = params.max ?? 6;
    if (a > b) return 'Discrete uniform minimum (a) cannot exceed maximum (b)';
  } else if (type === 'hypergeometric') {
    const N = params.population ?? 50;
    const K = params.successes ?? 20;
    const n = params.draws ?? 10;
    if (K > N) return 'Hypergeometric successes (K) cannot exceed population (N)';
    if (n > N) return 'Hypergeometric draws (n) cannot exceed population (N)';
  }

  return null;
}

/**
 * Mathematical formula metadata for documentation and LaTeX rendering
 */
export interface DistributionMathFormula {
  pdfFormula: string;
  cdfFormula: string;
  meanFormula: string;
  varianceFormula: string;
  supportFormula: string;
  latexPdf: string;
  latexCdf: string;
  exampleUseCases: string[];
}

export const DISTRIBUTION_MATH: Record<DistributionType, DistributionMathFormula> = {
  uniform: {
    pdfFormula: 'f(x) = 1 / (b - a)',
    cdfFormula: 'F(x) = (x - a) / (b - a)',
    meanFormula: 'E[X] = (a + b) / 2',
    varianceFormula: 'Var(X) = (b - a)² / 12',
    supportFormula: 'x ∈ [a, b]',
    latexPdf: 'f(x) = \\frac{1}{b - a}, \\quad a \\le x \\le b',
    latexCdf: 'F(x) = \\frac{x - a}{b - a}',
    exampleUseCases: ['Random number seeds', 'Uninformed priors', 'Round-off error modeling'],
  },
  normal: {
    pdfFormula: 'f(x) = (1 / (σ√(2π))) · exp(-(x - μ)² / (2σ²))',
    cdfFormula: 'F(x) = Φ((x - μ) / σ) = 0.5 · (1 + erf((x - μ) / (σ√2)))',
    meanFormula: 'E[X] = μ',
    varianceFormula: 'Var(X) = σ²',
    supportFormula: 'x ∈ (-∞, +∞)',
    latexPdf: 'f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} e^{-\\frac{(x-\\mu)^2}{2\\sigma^2}}',
    latexCdf: 'F(x) = \\frac{1}{2}\\left[1 + \\text{erf}\\left(\\frac{x-\\mu}{\\sigma\\sqrt{2}}\\right)\\right]',
    exampleUseCases: ['Measurement noise', 'Central Limit Theorem sums', 'Financial log-returns'],
  },
  exponential: {
    pdfFormula: 'f(x) = λ · exp(-λx)',
    cdfFormula: 'F(x) = 1 - exp(-λx)',
    meanFormula: 'E[X] = 1 / λ',
    varianceFormula: 'Var(X) = 1 / λ²',
    supportFormula: 'x ∈ [0, +∞)',
    latexPdf: 'f(x) = \\lambda e^{-\\lambda x}, \\quad x \\ge 0',
    latexCdf: 'F(x) = 1 - e^{-\\lambda x}',
    exampleUseCases: ['Waiting times between events', 'Customer arrivals', 'Radioactive decay'],
  },
  gamma: {
    pdfFormula: 'f(x) = (x^(k-1) · exp(-x/θ)) / (θ^k · Γ(k))',
    cdfFormula: 'F(x) = γ(k, x/θ) / Γ(k)',
    meanFormula: 'E[X] = k · θ',
    varianceFormula: 'Var(X) = k · θ²',
    supportFormula: 'x ∈ (0, +∞)',
    latexPdf: 'f(x) = \\frac{x^{k-1} e^{-x/\\theta}}{\\theta^k \\Gamma(k)}',
    latexCdf: 'F(x) = \\frac{\\gamma(k, x/\\theta)}{\\Gamma(k)}',
    exampleUseCases: ['Aggregate insurance claims', 'Queue service times', 'Precipitation modeling'],
  },
  beta: {
    pdfFormula: 'f(x) = (x^(α-1) · (1-x)^(β-1)) / B(α, β)',
    cdfFormula: 'F(x) = I_x(α, β)',
    meanFormula: 'E[X] = α / (α + β)',
    varianceFormula: 'Var(X) = (αβ) / ((α+β)² · (α+β+1))',
    supportFormula: 'x ∈ [0, 1]',
    latexPdf: 'f(x) = \\frac{x^{\\alpha-1}(1-x)^{\\beta-1}}{\\text{B}(\\alpha, \\beta)}',
    latexCdf: 'F(x) = I_x(\\alpha, \\beta)',
    exampleUseCases: ['Bayesian prior on probabilities', 'A/B test conversion rates', 'Task completion proportions'],
  },
  weibull: {
    pdfFormula: 'f(x) = (k/λ) · (x/λ)^(k-1) · exp(-(x/λ)^k)',
    cdfFormula: 'F(x) = 1 - exp(-(x/λ)^k)',
    meanFormula: 'E[X] = λ · Γ(1 + 1/k)',
    varianceFormula: 'Var(X) = λ² · [Γ(1 + 2/k) - (Γ(1 + 1/k))²]',
    supportFormula: 'x ∈ [0, +∞)',
    latexPdf: 'f(x) = \\frac{k}{\\lambda}\\left(\\frac{x}{\\lambda}\\right)^{k-1} e^{-(x/\\lambda)^k}',
    latexCdf: 'F(x) = 1 - e^{-(x/\\lambda)^k}',
    exampleUseCases: ['Material fatigue analysis', 'Component failure lifetimes', 'Wind speed distributions'],
  },
  lognormal: {
    pdfFormula: 'f(x) = (1 / (xσ√(2π))) · exp(-(ln(x) - μ)² / (2σ²))',
    cdfFormula: 'F(x) = Φ((ln(x) - μ) / σ)',
    meanFormula: 'E[X] = exp(μ + σ²/2)',
    varianceFormula: 'Var(X) = (exp(σ²) - 1) · exp(2μ + σ²)',
    supportFormula: 'x ∈ (0, +∞)',
    latexPdf: 'f(x) = \\frac{1}{x\\sigma\\sqrt{2\\pi}} e^{-\\frac{(\\ln x - \\mu)^2}{2\\sigma^2}}',
    latexCdf: 'F(x) = \\Phi\\left(\\frac{\\ln x - \\mu}{\\sigma}\\right)',
    exampleUseCases: ['Asset prices (Black-Scholes)', 'Income distribution', 'File sizes in networks'],
  },
  triangular: {
    pdfFormula: 'Piecewise linear peaking at c',
    cdfFormula: 'Piecewise quadratic from a to b',
    meanFormula: 'E[X] = (a + b + c) / 3',
    varianceFormula: 'Var(X) = (a² + b² + c² - ab - ac - bc) / 18',
    supportFormula: 'x ∈ [a, b]',
    latexPdf: 'f(x) = \\begin{cases} \\frac{2(x-a)}{(b-a)(c-a)} & a \\le x \\le c \\\\ \\frac{2(b-x)}{(b-a)(b-c)} & c < x \\le b \\end{cases}',
    latexCdf: 'F(x) = \\begin{cases} \\frac{(x-a)^2}{(b-a)(c-a)} & a \\le x \\le c \\\\ 1 - \\frac{(b-x)^2}{(b-a)(b-c)} & c < x \\le b \\end{cases}',
    exampleUseCases: ['Project scheduling (PERT/CPM)', 'Expert opinion elicitation', 'Cost estimation under uncertainty'],
  },
  'chi-square': {
    pdfFormula: 'f(x) = (x^(k/2-1) · exp(-x/2)) / (2^(k/2) · Γ(k/2))',
    cdfFormula: 'F(x) = γ(k/2, x/2) / Γ(k/2)',
    meanFormula: 'E[X] = k',
    varianceFormula: 'Var(X) = 2k',
    supportFormula: 'x ∈ (0, +∞)',
    latexPdf: 'f(x) = \\frac{x^{k/2 - 1} e^{-x/2}}{2^{k/2}\\Gamma(k/2)}',
    latexCdf: 'F(x) = \\frac{\\gamma(k/2, x/2)}{\\Gamma(k/2)}',
    exampleUseCases: ['Goodness-of-fit hypothesis testing', 'Contingency table independence tests', 'Sample variance distribution'],
  },
  'student-t': {
    pdfFormula: 'f(x) = (Γ((ν+1)/2) / (√(νπ) · Γ(ν/2))) · (1 + x²/ν)^(-(ν+1)/2)',
    cdfFormula: 'F(x) via Regularized Incomplete Beta',
    meanFormula: 'E[X] = 0 (for ν > 1)',
    varianceFormula: 'Var(X) = ν / (ν - 2) (for ν > 2)',
    supportFormula: 'x ∈ (-∞, +∞)',
    latexPdf: 'f(x) = \\frac{\\Gamma\\left(\\frac{\\nu+1}{2}\\right)}{\\sqrt{\\nu\\pi}\\,\\Gamma\\left(\\frac{\\nu}{2}\\right)} \\left(1 + \\frac{x^2}{\\nu}\\right)^{-\\frac{\\nu+1}{2}}',
    latexCdf: 'F(x) = 1 - \\frac{1}{2} I_{\\frac{\\nu}{\\nu+x^2}}\\left(\\frac{\\nu}{2}, \\frac{1}{2}\\right)',
    exampleUseCases: ['Small-sample confidence intervals', 'Financial asset fat-tail return modeling', 'Robust regression error terms'],
  },
  'f-distribution': {
    pdfFormula: 'Ratio of scaled chi-square variables',
    cdfFormula: 'F(x) = I_{(d₁x)/(d₁x + d₂)}(d₁/2, d₂/2)',
    meanFormula: 'E[X] = d₂ / (d₂ - 2) (for d₂ > 2)',
    varianceFormula: 'Var(X) = 2d₂²(d₁ + d₂ - 2) / (d₁(d₂ - 2)²(d₂ - 4))',
    supportFormula: 'x ∈ (0, +∞)',
    latexPdf: 'f(x) = \\frac{1}{\\text{B}\\left(\\frac{d_1}{2}, \\frac{d_2}{2}\\right)} \\left(\\frac{d_1}{d_2}\\right)^{d_1/2} x^{d_1/2 - 1} \\left(1 + \\frac{d_1}{d_2}x\\right)^{-(d_1+d_2)/2}',
    latexCdf: 'F(x) = I_{\\frac{d_1 x}{d_1 x + d_2}}\\left(\\frac{d_1}{2}, \\frac{d_2}{2}\\right)',
    exampleUseCases: ['ANOVA variance comparison', 'Linear model F-tests', 'Ratio of independent variances'],
  },
  bernoulli: {
    pdfFormula: 'P(X = k) = p^k · (1 - p)^(1-k), k ∈ {0, 1}',
    cdfFormula: 'F(x) = 0 (x < 0), 1-p (0 ≤ x < 1), 1 (x ≥ 1)',
    meanFormula: 'E[X] = p',
    varianceFormula: 'Var(X) = p · (1 - p)',
    supportFormula: 'x ∈ {0, 1}',
    latexPdf: 'P(X = k) = p^k (1-p)^{1-k}, \\quad k \\in \\{0, 1\\}',
    latexCdf: 'F(x) = (1-p)\\mathbf{1}_{[0, 1)}(x) + \\mathbf{1}_{[1, \\infty)}(x)',
    exampleUseCases: ['Single coin flip', 'Machine component pass/fail', 'Binary indicator variables'],
  },
  binomial: {
    pdfFormula: 'P(X = k) = (n choose k) · p^k · (1 - p)^(n-k)',
    cdfFormula: 'F(x) = I_{1-p}(n - k, k + 1)',
    meanFormula: 'E[X] = n · p',
    varianceFormula: 'Var(X) = n · p · (1 - p)',
    supportFormula: 'x ∈ {0, 1, ..., n}',
    latexPdf: 'P(X = k) = \\binom{n}{k} p^k (1-p)^{n-k}',
    latexCdf: 'F(k) = I_{1-p}(n-k, k+1)',
    exampleUseCases: ['Quality control defect counts', 'Clinical trial cure counts', 'Click-through rates'],
  },
  poisson: {
    pdfFormula: 'P(X = k) = (λ^k · exp(-λ)) / k!',
    cdfFormula: 'F(x) = 1 - γ(k+1, λ) / Γ(k+1)',
    meanFormula: 'E[X] = λ',
    varianceFormula: 'Var(X) = λ',
    supportFormula: 'x ∈ {0, 1, 2, ...}',
    latexPdf: 'P(X = k) = \\frac{\\lambda^k e^{-\\lambda}}{k!}',
    latexCdf: 'F(k) = e^{-\\lambda} \\sum_{j=0}^k \\frac{\\lambda^j}{j!}',
    exampleUseCases: ['Call center incoming calls', 'Server requests per minute', 'Insurance accident frequencies'],
  },
  geometric: {
    pdfFormula: 'P(X = k) = (1 - p)^(k-1) · p, k = 1, 2, ...',
    cdfFormula: 'F(k) = 1 - (1 - p)^k',
    meanFormula: 'E[X] = 1 / p',
    varianceFormula: 'Var(X) = (1 - p) / p²',
    supportFormula: 'x ∈ {1, 2, 3, ...}',
    latexPdf: 'P(X = k) = (1-p)^{k-1}p, \\quad k \\in \\{1, 2, \\dots\\}',
    latexCdf: 'F(k) = 1 - (1-p)^k',
    exampleUseCases: ['Number of attempts until first success', 'Lottery ticket purchases', 'Hardware retry cycles'],
  },
  'negative-binomial': {
    pdfFormula: 'P(X = k) = (k + r - 1 choose k) · p^r · (1 - p)^k',
    cdfFormula: 'F(k) = I_p(r, k + 1)',
    meanFormula: 'E[X] = r · (1 - p) / p',
    varianceFormula: 'Var(X) = r · (1 - p) / p²',
    supportFormula: 'x ∈ {0, 1, 2, ...}',
    latexPdf: 'P(X = k) = \\binom{k+r-1}{k} p^r (1-p)^k',
    latexCdf: 'F(k) = I_p(r, k+1)',
    exampleUseCases: ['Overdispersed count data', 'Epidemiological transmissions', 'Sales customer dropouts'],
  },
  'discrete-uniform': {
    pdfFormula: 'P(X = k) = 1 / (b - a + 1), k ∈ {a, a+1, ..., b}',
    cdfFormula: 'F(k) = (k - a + 1) / (b - a + 1)',
    meanFormula: 'E[X] = (a + b) / 2',
    varianceFormula: 'Var(X) = ((b - a + 1)² - 1) / 12',
    supportFormula: 'x ∈ {a, ..., b}',
    latexPdf: 'P(X = k) = \\frac{1}{b - a + 1}, \\quad a \\le k \\le b',
    latexCdf: 'F(k) = \\frac{\\lfloor k \\rfloor - a + 1}{b - a + 1}',
    exampleUseCases: ['Fair die roll (1 to 6)', 'Random lottery number picks', 'Discrete permutation indices'],
  },
  categorical: {
    pdfFormula: 'P(X = k) = p_k, k ∈ {0, 1, ..., K-1}',
    cdfFormula: 'F(k) = Σ_{i=0}^k p_i',
    meanFormula: 'E[X] = Σ k · p_k',
    varianceFormula: 'Var(X) = E[X²] - (E[X])²',
    supportFormula: 'x ∈ {0, 1, ..., K-1}',
    latexPdf: 'P(X = k) = p_k, \\quad \\sum_{k=0}^{K-1} p_k = 1',
    latexCdf: 'F(k) = \\sum_{i=0}^k p_i',
    exampleUseCases: ['Classification labels', 'Multi-state transition modeling', 'Genetic allele frequencies'],
  },
  cauchy: {
    pdfFormula: 'f(x) = 1 / [π γ (1 + ((x - x₀)/γ)²)]',
    cdfFormula: 'F(x) = 1/2 + (1/π) arctan((x - x₀)/γ)',
    meanFormula: 'Undefined',
    varianceFormula: 'Undefined',
    supportFormula: 'x ∈ (-∞, +∞)',
    latexPdf: 'f(x) = \\frac{1}{\\pi \\gamma \\left[1 + \\left(\\frac{x - x_0}{\\gamma}\\right)^2\\right]}',
    latexCdf: 'F(x) = \\frac{1}{2} + \\frac{1}{\\pi}\\arctan\\!\\left(\\frac{x - x_0}{\\gamma}\\right)',
    exampleUseCases: ['Extreme fat-tailed returns', 'Resonance physics', 'Ratio of two standard normals'],
  },
  laplace: {
    pdfFormula: 'f(x) = (1 / 2b) exp(-|x - μ| / b)',
    cdfFormula: 'F(x) = 0.5 exp((x - μ)/b) for x < μ; 1 - 0.5 exp(-(x - μ)/b) for x ≥ μ',
    meanFormula: 'E[X] = μ',
    varianceFormula: 'Var(X) = 2b²',
    supportFormula: 'x ∈ (-∞, +∞)',
    latexPdf: 'f(x) = \\frac{1}{2b}\\exp\\!\\left(-\\frac{|x - \\mu|}{b}\\right)',
    latexCdf: 'F(x) = \\begin{cases} \\frac{1}{2}e^{(x-\\mu)/b} & x < \\mu \\\\ 1 - \\frac{1}{2}e^{-(x-\\mu)/b} & x \\ge \\mu \\end{cases}',
    exampleUseCases: ['Differential privacy noise', 'L1-regularized priors', 'High-frequency return spikes'],
  },
  pareto: {
    pdfFormula: 'f(x) = α xₘ^α / x^(α + 1), x ≥ xₘ',
    cdfFormula: 'F(x) = 1 - (xₘ / x)^α',
    meanFormula: 'E[X] = α xₘ / (α - 1) for α > 1',
    varianceFormula: 'Var(X) = xₘ² α / [(α - 1)² (α - 2)] for α > 2',
    supportFormula: 'x ∈ [xₘ, +∞)',
    latexPdf: 'f(x) = \\frac{\\alpha x_m^{\\alpha}}{x^{\\alpha+1}}, \\quad x \\ge x_m',
    latexCdf: 'F(x) = 1 - \\left(\\frac{x_m}{x}\\right)^{\\alpha}',
    exampleUseCases: ['Wealth & income tails', 'Catastrophe insurance severity', 'Extreme market drawdowns'],
  },
  hypergeometric: {
    pdfFormula: 'P(X = k) = C(K, k) C(N - K, n - k) / C(N, n)',
    cdfFormula: 'F(k) = Σ_{i=max(0, n+K-N)}^k P(X = i)',
    meanFormula: 'E[X] = n K / N',
    varianceFormula: 'Var(X) = n (K/N) (1 - K/N) (N - n)/(N - 1)',
    supportFormula: 'k ∈ {max(0, n+K-N), ..., min(n, K)}',
    latexPdf: 'P(X = k) = \\frac{\\binom{K}{k}\\binom{N-K}{n-k}}{\\binom{N}{n}}',
    latexCdf: 'F(k) = \\sum_{i=\\max(0, n+K-N)}^k P(X = i)',
    exampleUseCases: ['Quality-control sampling without replacement', 'Finite-population credit default pools', 'Card/deck probabilities'],
  },
};

export { CONTINUOUS_DISTRIBUTIONS, DISCRETE_DISTRIBUTIONS };
export { normalQuantile } from "./mathUtils";
