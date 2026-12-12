import React from "react";
import { motion } from "framer-motion";
import {
  ArrowRight,
  BookOpen,
  ExternalLink,
  GitBranch,
  Sigma,
  Cpu,
  Sparkles,
  Library,
} from "lucide-react";
import { FloatingModal, NeonButton } from "./GlassPrimitives";
import { LatexRender } from "./LatexFormulaBuilder";

export const DOCS_URL = "https://xylium117.github.io/quanteon/";

/**
 * Renders prose paragraphs with inline KaTeX math delimited by `$ ... $`.
 */
const RichMathText: React.FC<{ text: string; className?: string }> = ({
  text,
  className = "",
}) => {
  const parts = text.split(/(\$[^$]+\$)/g);
  return (
    <span className={className}>
      {parts.map((part, idx) => {
        if (part.startsWith("$") && part.endsWith("$") && part.length > 2) {
          return (
            <LatexRender
              key={idx}
              latex={part.slice(1, -1)}
              className="mx-0.5 text-[var(--q-text)]"
            />
          );
        }
        return <React.Fragment key={idx}>{part}</React.Fragment>;
      })}
    </span>
  );
};

interface FlowStep {
  title: string;
  detail: string;
  accent?: "primary" | "secondary" | "accent";
}

interface EquationBlock {
  label: string;
  latex: string;
  explanation: string;
}

interface MechanismBlock {
  name: string;
  latex?: string;
  paragraphs: string[];
}

interface WikiRef {
  title: string;
  url: string;
}

interface PageGuideSpec {
  title: string;
  subtitle: string;
  overview: string[];
  flow: FlowStep[];
  equations: EquationBlock[];
  mechanisms: MechanismBlock[];
  interpretation: string[];
  references: WikiRef[];
}

const PAGE_GUIDES: Record<string, PageGuideSpec> = {
  overview: {
    title: "Overview — Quantitative Engine Architecture",
    subtitle: "Stochastic simulation, statistical inference, and numerical optimization",
    overview: [
      "In quantitative finance, physics, and engineering, outcomes such as portfolio returns, project completion times, or structural failure loads depend on uncertain inputs that cannot be predicted with certainty. Replacing each uncertain input with a single average number produces a misleading point forecast because nonlinear formulas do not preserve averages—a mathematical fact known as Jensen's inequality ($\\mathbb{E}[f(X)] \\ne f(\\mathbb{E}[X])$). Quanteon solves this by modeling every uncertain input as a random variable governed by a probability distribution and propagating that uncertainty through the entire system of equations.",
      "Executing a simulation invokes a Monte Carlo integration engine. Rather than attempting to evaluate a high-dimensional analytical integral by hand, the engine generates $N$ independent or low-discrepancy realizations of the input vector $X^{(1)}, \\dots, X^{(N)}$, evaluates every derived equation in topological dependency order, and accumulates descriptive statistics, empirical percentiles, and extreme tail risk metrics across the resulting sample.",
    ],
    flow: [
      { title: "1. Probabilistic Model", detail: "Inputs $X \\sim P(\\theta)$ & formulas $f(X)$", accent: "primary" },
      { title: "2. Random Sampling", detail: "Xoshiro128** / Quasi-MC draws", accent: "accent" },
      { title: "3. Online Moments", detail: "Welford mean, variance & quantiles", accent: "secondary" },
      { title: "4. Decision Analytics", detail: "Risk, sensitivity & allocation", accent: "primary" },
    ],
    equations: [
      {
        label: "Sample Mean & Strong Law of Large Numbers",
        latex: "\\bar{Y}_N = \\frac{1}{N} \\sum_{i=1}^{N} Y_i \\xrightarrow{\\text{a.s.}} \\mathbb{E}[Y]",
        explanation:
          "By Kolmogorov's Strong Law of Large Numbers, the arithmetic average $\\bar{Y}_N$ of $N$ independent realizations with finite expectation converges almost surely to the true theoretical mean $\\mathbb{E}[Y]$ as $N \\to \\infty$.",
      },
      {
        label: "Welford's Numerically Stable Online Variance",
        latex: "\\bar{Y}_n = \\bar{Y}_{n-1} + \\frac{Y_n - \\bar{Y}_{n-1}}{n}, \\qquad M_{2,n} = M_{2,n-1} + (Y_n - \\bar{Y}_{n-1})(Y_n - \\bar{Y}_n), \\qquad s^2 = \\frac{M_{2,N}}{N - 1}",
        explanation:
          "Computing variance with the textbook formula $\\frac{1}{N-1}(\\sum Y_i^2 - N\\bar{Y}^2)$ suffers from catastrophic floating-point cancellation when $\\bar{Y}$ is much larger than $s$. Welford's single-pass recurrence updates centered residuals incrementally, guaranteeing full double-precision accuracy even across millions of draws.",
      },
    ],
    mechanisms: [
      {
        name: "Topological Execution & Distribution Mapping",
        paragraphs: [
          "Before running the first iteration, the engine parses every formula into an Abstract Syntax Tree (AST) and constructs a Directed Acyclic Graph (DAG) of symbol dependencies. Using Kahn's topological sorting algorithm, intermediate variables are ordered strictly before any equation that references them, while circular definitions are caught and rejected before execution begins.",
          "During each simulated trial, raw uniform draws $u \\in [0, 1)$ are transformed into each variable's target probability distribution using mathematically exact methods: inverse cumulative distribution inversion for Uniform, Exponential, and Triangular variables; the Box–Muller polar transform for Gaussian variables; and Marsaglia–Tsang rejection sampling for Gamma and Beta families.",
        ],
      },
      {
        name: "Deterministic Seeded PRNG (Xoshiro128**)",
        paragraphs: [
          "All pseudo-random streams are produced by a 128-bit state Xoshiro128** shift-register generator initialized from a user-specified integer seed via SplitMix32. Combining two 32-bit unsigned outputs yields a full 53-bit IEEE-754 floating-point number uniformly distributed on $[0, 1)$ with zero arbitrary-precision heap overhead.",
          "Because the algorithm is purely deterministic, supplying the same seed reproduces the exact same sequence of random trajectories—enabling controlled scientific comparisons when modifying a single parameter or formula.",
        ],
      },
    ],
    interpretation: [
      "Evaluate the Sample Mean alongside the Standard Deviation $s$ and the $P_5$–$P_{95}$ interval: two strategies can share an identical expected value while exhibiting drastically different downside dispersion.",
      "Skewness ($\\gamma_1$) indicates asymmetry—positive skew signals a long right tail of upside outcomes, whereas negative skew warns of rare, severe downside shocks. Excess kurtosis ($\\kappa$) measures tail heaviness relative to a Gaussian distribution ($\\kappa = 0$).",
    ],
    references: [
      { title: "Monte Carlo method", url: "https://en.wikipedia.org/wiki/Monte_Carlo_method" },
      { title: "Jensen's inequality", url: "https://en.wikipedia.org/wiki/Jensen%27s_inequality" },
      { title: "Welford's online algorithm", url: "https://en.wikipedia.org/wiki/Algorithms_for_calculating_variance#Welford's_online_algorithm" },
      { title: "Xorshift / Xoshiro PRNG", url: "https://en.wikipedia.org/wiki/Xorshift" },
      { title: "Law of large numbers", url: "https://en.wikipedia.org/wiki/Law_of_large_numbers" },
    ],
  },

  studio: {
    title: "Simulation Studio — Monte Carlo & Sampling Theory",
    subtitle: "Integration theory, variance reduction, quasi-random sequences, and convergence",
    overview: [
      "Monte Carlo simulation is a computational framework for estimating the probability distribution and expected value of a function $Y = f(X_1, \\dots, X_d)$ when the underlying $d$-dimensional integral cannot be solved in closed form. Classical grid-based numerical integration (such as the trapezoidal rule or Simpson's rule) requires $M^d$ evaluation points, which explodes exponentially as dimension $d$ grows—a barrier known as the curse of dimensionality.",
      "Monte Carlo integration bypasses this barrier by sampling $N$ points from the joint input density and averaging the evaluated outputs. Although standard random sampling converges at a dimension-independent rate of $\\mathcal{O}(N^{-1/2})$, its fluctuations can be dramatically reduced by choosing smarter sampling strategies that either enforce even spatial coverage (Stratified, Latin Hypercube, Quasi-Monte Carlo) or cancel estimator noise algebraically (Antithetic Variates, Importance Sampling).",
    ],
    flow: [
      { title: "1. Input Laws", detail: "$X_j \\sim D_j(\\theta_j)$ for $j = 1..d$", accent: "primary" },
      { title: "2. Sampling Strategy", detail: "IID, Stratified, LHS, QMC", accent: "accent" },
      { title: "3. AST DAG Solver", detail: "Evaluate formulas in order", accent: "secondary" },
      { title: "4. Statistical Summary", detail: "Histogram, CDF & CI bands", accent: "primary" },
    ],
    equations: [
      {
        label: "Monte Carlo Estimator & Standard Error",
        latex: "\\hat{\\mu}_N = \\frac{1}{N} \\sum_{i=1}^{N} f\\!\\left(X^{(i)}\\right) \\approx \\int_{\\mathbb{R}^d} f(x)\\,p(x)\\,dx, \\qquad \\text{SE}(\\hat{\\mu}_N) = \\frac{\\sigma}{\\sqrt{N}}",
        explanation:
          "Because the standard error scales with $1/\\sqrt{N}$, reducing estimation error by a factor of $10$ under plain random sampling requires $100\\times$ as many iterations. The $95\\%$ confidence interval $\\hat{\\mu}_N \\pm 1.96\\,\\text{SE}$ quantifies the remaining numerical uncertainty.",
      },
      {
        label: "Koksma–Hlawka Inequality (Quasi-Monte Carlo Convergence)",
        latex: "\\left|\\frac{1}{N}\\sum_{i=1}^{N} f(x_i) - \\int_{[0,1]^d} f(x)\\,dx\\right| \\le V_{\\text{HK}}(f)\\,D_N^*(x_1, \\dots, x_N) = \\mathcal{O}\\!\\left(\\frac{(\\log N)^d}{N}\\right)",
        explanation:
          "This foundational theorem proves that integration error for deterministic low-discrepancy point sets is bounded by the Hardy–Krause variation $V_{\\text{HK}}(f)$ of the function multiplied by the star discrepancy $D_N^*$ of the point set, achieving nearly $\\mathcal{O}(1/N)$ convergence on smooth integrands.",
      },
    ],
    mechanisms: [
      {
        name: "1. Standard Monte Carlo (IID Pseudo-Random Sampling)",
        latex: "\\text{Var}(\\hat{\\mu}_N) = \\frac{\\sigma^2}{N}, \\qquad \\text{RMSE} = \\mathcal{O}\\!\\left(N^{-1/2}\\right)",
        paragraphs: [
          "Standard Monte Carlo draws $N$ independent and identically distributed (IID) vectors uniformly across the unit hypercube $[0, 1)^d$ using the seeded Xoshiro128** generator. Because every sample is statistically independent of all others, the Central Limit Theorem guarantees an unbiased estimator with easily computed confidence intervals regardless of how discontinuous or high-dimensional the model is.",
          "Its main weakness is random clumping: purely random points naturally leave large empty voids in some regions while crowding together in others, causing the sample average to wander slowly toward the true expectation at rate $N^{-1/2}$.",
        ],
      },
      {
        name: "2. Stratified Sampling (Law of Total Variance)",
        latex: "\\text{Var}(\\hat{\\mu}_{\\text{strat}}) = \\sum_{k=1}^{K} \\frac{w_k^2\\,\\sigma_k^2}{n_k} \\le \\text{Var}(\\hat{\\mu}_{\\text{IID}}), \\qquad n_k^{\\text{Neyman}} = N\\,\\frac{w_k\\sigma_k}{\\sum_{j=1}^K w_j\\sigma_j}",
        paragraphs: [
          "Stratified sampling resolves random clumping by partitioning the sample space into $K$ mutually exclusive, exhaustive sub-regions (strata) with known probability weights $w_k$, and drawing $n_k$ samples independently inside each stratum. By the Law of Total Variance, total variance splits into within-stratum variance plus between-stratum variance; fixing the sample count in every stratum eliminates between-stratum variance completely.",
          "With proportional allocation ($n_k = N w_k$), the estimator variance is mathematically guaranteed never to exceed plain Monte Carlo. When stratum standard deviations $\\sigma_k$ differ, Neyman optimal allocation assigns more samples to noisier strata ($n_k \\propto w_k \\sigma_k$), achieving the minimum possible variance for a given partition.",
        ],
      },
      {
        name: "3. Latin Hypercube Sampling (LHS)",
        latex: "U_{i,j} = \\frac{\\pi_j(i) - 1 + \\xi_{i,j}}{N}, \\qquad \\xi_{i,j} \\sim \\mathcal{U}(0, 1)",
        paragraphs: [
          "Full multi-dimensional stratification breaks down when a model has many inputs because dividing each of $d$ axes into $m$ bins creates $m^d$ hyper-cells. Latin Hypercube Sampling overcomes this by stratifying every single one-dimensional margin simultaneously: each variable's cumulative probability range $[0, 1]$ is split into $N$ equal-width intervals of width $1/N$.",
          "For each dimension $j$, an independent random permutation $\\pi_j$ of $\\{1, \\dots, N\\}$ assigns exactly one sample to every interval, with a uniform jitter $\\xi_{i,j}$ inside that interval. Like placing $N$ non-attacking rooks on an $N \\times N$ chessboard, every marginal projection has perfect coverage with only $N$ total model evaluations, dramatically reducing variance whenever the output is dominated by additive main effects.",
        ],
      },
      {
        name: "4. Antithetic Variates",
        latex: "\\hat{\\mu}_{\\text{anti}} = \\frac{1}{2}\\big(f(U) + f(1 - U)\\big), \\qquad \\text{Var}(\\hat{\\mu}_{\\text{anti}}) = \\frac{1}{2}\\Big(\\text{Var}(f) + \\text{Cov}\\big(f(U), f(1 - U)\\big)\\Big)",
        paragraphs: [
          "Antithetic variates exploit negative correlation to cancel random noise algebraically. For every uniform draw $U \\in (0, 1)^d$, the engine also evaluates its mirror reflection $1 - U$ (which maps to $-Z$ for symmetric Gaussian shocks). Because $1 - U$ has the exact same marginal distribution as $U$, averaging the pair remains strictly unbiased.",
          "Whenever the response function $f$ is monotonic in its inputs, an unusually high draw $f(U)$ is systematically paired with an unusually low draw $f(1 - U)$, making $\\text{Cov}(f(U), f(1 - U)) < 0$ and slashing estimator variance at virtually zero computational overhead.",
        ],
      },
      {
        name: "5. Importance Sampling (Change of Measure)",
        latex: "\\mathbb{E}_p[f(X)] = \\int f(x)\\,\\frac{p(x)}{q(x)}\\,q(x)\\,dx = \\mathbb{E}_q\\!\\left[f(X)\\,w(X)\\right], \\qquad w(x) = \\frac{p(x)}{q(x)}",
        paragraphs: [
          "When estimating rare-event probabilities—such as a 1-in-10,000 structural failure or a deep out-of-the-money option payoff—standard Monte Carlo wastes almost all iterations in the uninformative center of the distribution where $f(x) = 0$. Importance sampling resolves this by shifting the sampling distribution to an alternative proposal density $q(x)$ that concentrates draws directly inside the critical tail region.",
          "To preserve unbiasedness, each simulated outcome is multiplied by the Radon–Nikodym likelihood ratio $w(x) = p(x)/q(x)$, which down-weights over-sampled regions and up-weights under-sampled regions. Choosing $q(x)$ proportional to $|f(x)|p(x)$ can reduce variance by orders of magnitude.",
        ],
      },
      {
        name: "6. Quasi-Monte Carlo (Sobol, Halton, Faure) & Randomized QMC",
        paragraphs: [
          "Quasi-Monte Carlo replaces pseudo-random numbers with deterministic low-discrepancy sequences specifically engineered to fill $[0, 1)^d$ as uniformly as possible at every sample size $N$. Sobol sequences construct base-2 digital nets using primitive polynomials over $\\mathbb{F}_2$ and direction numbers; Halton sequences use van der Corput radical-inverse reflections in distinct prime bases ($2, 3, 5, \\dots$); Faure sequences generalize to prime bases $p \\ge d$ via Pascal's triangle generator matrices.",
          "Because deterministic QMC points are correlated across iterations, standard IID error formulas no longer apply directly. Randomized QMC (RQMC) applies a random Cranley–Patterson modulo-1 shift or Owen digital scrambling to the sequence, preserving low-discrepancy $\\mathcal{O}(N^{-1})$ convergence while restoring unbiasedness and valid confidence intervals across independent randomizations.",
        ],
      },
      {
        name: "7. Adaptive Sampling, Box–Muller Transform & Binning Rules",
        latex: "Z_1 = \\sqrt{-2\\ln U_1}\\cos(2\\pi U_2), \\qquad Z_2 = \\sqrt{-2\\ln U_1}\\sin(2\\pi U_2), \\qquad h = \\frac{2\\cdot\\text{IQR}}{N^{1/3}}",
        paragraphs: [
          "Adaptive sampling runs an initial exploratory pilot batch to estimate local variance across subregions of the domain, then dynamically concentrates remaining iterations where the integrand fluctuates most strongly. Uniform draws are mapped to Normal variates via the exact Box–Muller polar transform above, and to Gamma/Beta variates via Marsaglia–Tsang rejection sampling.",
          "For continuous outputs, histograms compute optimal bin widths using the Freedman–Diaconis rule $h = 2\\cdot\\text{IQR}\\cdot N^{-1/3}$, which adapts to both sample size and interquartile spread without being distorted by extreme outliers. For discrete or binary outputs (such as $\\{0, 4\\}$ in Estimating $\\pi$), observations are binned directly at their exact discrete values.",
        ],
      },
    ],
    interpretation: [
      "Convergence Plot: Monitor the running mean $\\hat{\\mu}_n$ alongside its $95\\%$ confidence envelope. Once the mean stabilizes and the confidence band narrows below your required precision, the simulation has converged.",
      "Empirical CDF: Plots $F_N(x) = \\frac{1}{N}\\sum_{i=1}^N \\mathbf{1}_{\\{Y_i \\le x\\}}$. By the Glivenko–Cantelli theorem, $F_N(x)$ converges uniformly across all $x \\in \\mathbb{R}$ to the true cumulative distribution function $F(x)$ as $N \\to \\infty$.",
    ],
    references: [
      { title: "Monte Carlo integration", url: "https://en.wikipedia.org/wiki/Monte_Carlo_integration" },
      { title: "Variance reduction", url: "https://en.wikipedia.org/wiki/Variance_reduction" },
      { title: "Stratified sampling", url: "https://en.wikipedia.org/wiki/Stratified_sampling" },
      { title: "Latin hypercube sampling", url: "https://en.wikipedia.org/wiki/Latin_hypercube_sampling" },
      { title: "Antithetic variates", url: "https://en.wikipedia.org/wiki/Antithetic_variates" },
      { title: "Importance sampling", url: "https://en.wikipedia.org/wiki/Importance_sampling" },
      { title: "Quasi-Monte Carlo method", url: "https://en.wikipedia.org/wiki/Quasi-Monte_Carlo_method" },
      { title: "Sobol sequence", url: "https://en.wikipedia.org/wiki/Sobol_sequence" },
      { title: "Halton sequence", url: "https://en.wikipedia.org/wiki/Halton_sequence" },
      { title: "Box–Muller transform", url: "https://en.wikipedia.org/wiki/Box%E2%80%93Muller_transform" },
      { title: "Freedman–Diaconis rule", url: "https://en.wikipedia.org/wiki/Freedman%E2%80%93Diaconis_rule" },
      { title: "Glivenko–Cantelli theorem", url: "https://en.wikipedia.org/wiki/Glivenko%E2%80%93Cantelli_theorem" },
    ],
  },

  distributions: {
    title: "Distribution Explorer — Probability Theory Reference",
    subtitle: "Probability density, cumulative distribution, moments, and special functions",
    overview: [
      "A probability distribution is a mathematical function that assigns probabilities to measurable subsets of a sample space in accordance with Kolmogorov's axioms: non-negativity ($\\mathbb{P}(A) \\ge 0$), unit total measure ($\\mathbb{P}(\\Omega) = 1$), and countable additivity over disjoint events.",
      "Continuous distributions describe quantities on a continuum using a probability density function $f(x)$ whose integral over $[a, b]$ equals $\\mathbb{P}(a \\le X \\le b)$; at any single exact point, probability is zero. Discrete distributions describe countable outcomes using a probability mass function $p(k) = \\mathbb{P}(X = k)$ summing to $1$.",
    ],
    flow: [
      { title: "1. Distribution Law", detail: "Continuous or discrete family", accent: "primary" },
      { title: "2. Parameterization", detail: "Location, scale & shape $\\theta$", accent: "accent" },
      { title: "3. Exact Evaluation", detail: "Closed-form PDF $f(x)$ & CDF $F(x)$", accent: "secondary" },
      { title: "4. Analytical Moments", detail: "Mean, variance, skew & kurtosis", accent: "primary" },
    ],
    equations: [
      {
        label: "PDF, CDF & Fundamental Theorem of Calculus",
        latex: "F(x) = \\mathbb{P}(X \\le x) = \\int_{-\\infty}^{x} f(t)\\,dt, \\qquad f(x) = \\frac{dF(x)}{dx}, \\qquad \\int_{-\\infty}^{\\infty} f(t)\\,dt = 1",
        explanation:
          "The cumulative distribution function $F(x)$ accumulates area under $f(t)$ from $-\\infty$ up to $x$, rising monotonically from $0$ to $1$. Any interval probability is simply $F(b) - F(a)$.",
      },
      {
        label: "Gaussian (Normal) & Log-Normal Densities",
        latex: "f_{\\mathcal{N}}(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} e^{-\\frac{(x-\\mu)^2}{2\\sigma^2}}, \\qquad f_{\\text{LN}}(x) = \\frac{1}{x\\sigma\\sqrt{2\\pi}} e^{-\\frac{(\\ln x - \\mu)^2}{2\\sigma^2}}",
        explanation:
          "The Normal distribution emerges whenever many small independent additive effects combine (Central Limit Theorem), whereas the Log-Normal emerges when independent positive growth factors multiply together, keeping $X > 0$ strictly positive.",
      },
      {
        label: "Standardized Higher Moments (Skewness & Excess Kurtosis)",
        latex: "\\gamma_1 = \\mathbb{E}\\!\\left[\\left(\\frac{X - \\mu}{\\sigma}\\right)^3\\right], \\qquad \\kappa = \\mathbb{E}\\!\\left[\\left(\\frac{X - \\mu}{\\sigma}\\right)^4\\right] - 3",
        explanation:
          "Standardizing by $(X - \\mu)/\\sigma$ makes shape metrics dimensionless. Skewness $\\gamma_1$ measures asymmetry; excess kurtosis $\\kappa$ measures whether extreme outliers occur more frequently ($\\kappa > 0$, leptokurtic) or less frequently ($\\kappa < 0$, platykurtic) than in a Normal distribution.",
      },
    ],
    mechanisms: [
      {
        name: "Special Functions (Gamma & Regularized Incomplete Beta)",
        latex: "\\Gamma(z) = \\int_0^{\\infty} t^{z-1} e^{-t}\\,dt, \\qquad B(a, b) = \\frac{\\Gamma(a)\\Gamma(b)}{\\Gamma(a + b)}",
        paragraphs: [
          "Families such as Gamma, Beta, Chi-Square, and Student-$t$ have cumulative distribution functions that cannot be written in terms of elementary functions like polynomials or exponentials. Quanteon evaluates their exact densities and CDFs using the Lanczos approximation for $\\ln \\Gamma(z)$, series/continued-fraction expansions for the lower incomplete gamma function, and Lentz's algorithm for the regularized incomplete beta function $I_x(a, b)$.",
        ],
      },
      {
        name: "Principled Distribution Selection",
        paragraphs: [
          "Selecting the right distribution reflects the physical or economic mechanism generating the data: use Normal for symmetric measurement errors, Log-Normal for strictly positive asset prices or incomes, Student-$t$ (with low degrees of freedom $\\nu$) for heavy-tailed market returns, Beta for unknown probabilities bounded on $[0, 1]$, Exponential or Gamma for waiting times between Poisson arrivals, and Triangular or PERT when only expert minimum, most-likely, and maximum bounds are available.",
        ],
      },
    ],
    interpretation: [
      "The peak of $f(x)$ identifies the mode (most likely value), while the point where $F(x) = 0.5$ is the median. In right-skewed distributions such as Log-Normal or Exponential, $\\text{Mode} < \\text{Median} < \\text{Mean}$.",
      "Regions where the CDF rises steeply correspond to high density peaks in the PDF; flat plateaus in the CDF indicate sparse tail regions.",
    ],
    references: [
      { title: "Probability distribution", url: "https://en.wikipedia.org/wiki/Probability_distribution" },
      { title: "Probability density function", url: "https://en.wikipedia.org/wiki/Probability_density_function" },
      { title: "Cumulative distribution function", url: "https://en.wikipedia.org/wiki/Cumulative_distribution_function" },
      { title: "Normal distribution", url: "https://en.wikipedia.org/wiki/Normal_distribution" },
      { title: "Log-normal distribution", url: "https://en.wikipedia.org/wiki/Log-normal_distribution" },
      { title: "Student's t-distribution", url: "https://en.wikipedia.org/wiki/Student%27s_t-distribution" },
      { title: "Gamma distribution", url: "https://en.wikipedia.org/wiki/Gamma_distribution" },
      { title: "Beta distribution", url: "https://en.wikipedia.org/wiki/Beta_distribution" },
      { title: "Poisson distribution", url: "https://en.wikipedia.org/wiki/Poisson_distribution" },
      { title: "Moment (mathematics)", url: "https://en.wikipedia.org/wiki/Moment_(mathematics)" },
    ],
  },

  lab: {
    title: "Probability Lab — Foundational Limit Theorems",
    subtitle: "Empirical verification of LLN, CLT, diffusive random walks, and Bayes' theorem",
    overview: [
      "Four classical results form the conceptual core of probability theory and stochastic processes: the Law of Large Numbers (long-run stability of sample averages), the Central Limit Theorem (universal emergence of the Gaussian bell curve), diffusive $\\sqrt{t}$ scaling of Random Walks (the discrete ancestor of Brownian motion), and Bayesian conditional probability updating (dramatically illustrated by the Monty Hall paradox).",
    ],
    flow: [
      { title: "1. Uniform Draws", detail: "Vectorized `Float32Array` PRNG", accent: "primary" },
      { title: "2. Experiment Kernel", detail: "LLN / CLT / Walk / Monty Hall", accent: "accent" },
      { title: "3. Aggregation", detail: "Running means, histograms & rates", accent: "secondary" },
      { title: "4. Theory Check", detail: "Compare empirical vs exact limits", accent: "primary" },
    ],
    equations: [
      {
        label: "Strong Law of Large Numbers (LLN)",
        latex: "\\mathbb{P}\\!\\left(\\lim_{n \\to \\infty} \\frac{1}{n}\\sum_{i=1}^{n} X_i = \\mu\\right) = 1",
        explanation:
          "Although every individual Bernoulli coin flip is unpredictable ($0$ or $1$), the cumulative proportion of heads converges almost surely to $\\mu = 0.50$, with random deviations shrinking proportionally to $1/\\sqrt{n}$.",
      },
      {
        label: "Lindeberg–Lévy Central Limit Theorem (CLT)",
        latex: "\\sqrt{n}\\,\\frac{\\bar{X}_n - \\mu}{\\sigma} \\xrightarrow{d} \\mathcal{N}(0, 1)",
        explanation:
          "Regardless of the starting shape of an IID distribution (provided $\\mu$ and $\\sigma^2$ are finite), the standardized mean of $n$ independent draws converges in distribution to a standard Normal bell curve. For $\\mathcal{U}(0, 1)$, the mean is $0.5$ and the standard deviation of the sample mean is $1/\\sqrt{12n}$.",
      },
      {
        label: "Symmetric 1D Random Walk & Diffusive Scaling",
        latex: "S_t = \\sum_{k=1}^{t} \\varepsilon_k, \\quad \\varepsilon_k \\in \\{-1, +1\\}, \\qquad \\mathbb{E}[S_t] = 0, \\quad \\text{SD}(S_t) = \\sqrt{t}",
        explanation:
          "By Donsker's Invariance Principle, rescaling $S_t / \\sqrt{t}$ converges to continuous Brownian motion. Because independent variances add linearly ($\\text{Var}(S_t) = t$), typical displacement grows as $\\sqrt{t}$ rather than linearly with $t$.",
      },
      {
        label: "Monty Hall Conditional Probability via Bayes' Theorem",
        latex: "\\mathbb{P}(C_3 \\mid H_2) = \\frac{\\mathbb{P}(H_2 \\mid C_3)\\,\\mathbb{P}(C_3)}{\\mathbb{P}(H_2)} = \\frac{1 \\cdot \\frac{1}{3}}{\\frac{1}{2}} = \\frac{2}{3}",
        explanation:
          "If you initially select Door 1 and the host knowingly opens Door 2 revealing a goat (event $H_2$), Bayes' theorem updates the posterior probability that the prize lies behind Door 3 ($C_3$) from $1/3$ to $2/3$, while Door 1 remains $1/3$.",
      },
    ],
    mechanisms: [
      {
        name: "Irwin–Hall Distribution & CLT Convergence",
        paragraphs: [
          "The average of $n$ independent $\\mathcal{U}(0, 1)$ variables follows a scaled Irwin–Hall distribution. At $n = 1$, the density is a flat rectangle; at $n = 2$, convolving two uniform densities creates an exact symmetric triangle; at $n = 3$, it becomes a smooth piecewise quadratic; and by $n = 12$, its kurtosis and tails are already virtually indistinguishable from an exact Gaussian bell curve.",
        ],
      },
      {
        name: "Automatic Compute Path Selection",
        paragraphs: [
          "To minimize execution latency, small and medium trial counts run synchronously in a tight typed-array Mulberry32 loop on the CPU without asynchronous GPU buffer copy overhead, while very large workloads can dispatch in parallel when hardware WebGPU compute shaders are available.",
        ],
      },
    ],
    interpretation: [
      "In the Monty Hall chart, translucent gray background bars show exact Bayesian expectations ($33.33\\%$ Stay vs. $66.67\\%$ Switch), while the foreground bars show simulated frequencies converging onto those exact heights as trial count increases.",
      "In Random Walk, trajectories frequently spend a large fraction of time strictly positive or strictly negative—a counterintuitive phenomenon formalized by Lévy's Arcsine Law.",
    ],
    references: [
      { title: "Law of large numbers", url: "https://en.wikipedia.org/wiki/Law_of_large_numbers" },
      { title: "Central limit theorem", url: "https://en.wikipedia.org/wiki/Central_limit_theorem" },
      { title: "Irwin–Hall distribution", url: "https://en.wikipedia.org/wiki/Irwin%E2%80%93Hall_distribution" },
      { title: "Random walk", url: "https://en.wikipedia.org/wiki/Random_walk" },
      { title: "Brownian motion", url: "https://en.wikipedia.org/wiki/Brownian_motion" },
      { title: "Arcsine laws (Wiener process)", url: "https://en.wikipedia.org/wiki/Arcsine_laws_(Wiener_process)" },
      { title: "Monty Hall problem", url: "https://en.wikipedia.org/wiki/Monty_Hall_problem" },
      { title: "Bayes' theorem", url: "https://en.wikipedia.org/wiki/Bayes%27_theorem" },
    ],
  },

  risk: {
    title: "Risk Analysis — Coherent Tail Risk Theory",
    subtitle: "Order statistics, Value at Risk (VaR), Expected Shortfall (CVaR), and exceedance",
    overview: [
      "Standard deviation treats unexpected profits and unexpected losses symmetrically, making it an incomplete measure of financial or operational risk. Tail risk theory focuses exclusively on the adverse lower tail of the outcome distribution, quantifying both how likely severe losses are and how extreme they become when rare tail thresholds are breached.",
    ],
    flow: [
      { title: "1. Empirical Sample", detail: "$N$ simulated outcomes $Y_1 \\dots Y_N$", accent: "primary" },
      { title: "2. Order Statistics", detail: "Sort $Y_{(1)} \\le Y_{(2)} \\le \\dots \\le Y_{(N)}$", accent: "accent" },
      { title: "3. Tail Thresholds", detail: "Locate $(1 - \\alpha)$ quantile", accent: "secondary" },
      { title: "4. Tail Average", detail: "Compute CVaR & survival curve", accent: "primary" },
    ],
    equations: [
      {
        label: "Value at Risk (VaR at confidence level α)",
        latex: "\\text{VaR}_{\\alpha}(Y) = \\inf\\{y \\in \\mathbb{R} : \\mathbb{P}(Y \\le y) \\ge 1 - \\alpha\\}",
        explanation:
          "Defined as the $(1 - \\alpha)$ quantile of the empirical distribution. At $\\alpha = 95\\%$, $95\\%$ of simulated outcomes exceed $\\text{VaR}_{0.95}$ while $5\\%$ fall below it. However, VaR is blind to the magnitude of losses beyond that cutoff.",
      },
      {
        label: "Conditional Value at Risk (CVaR / Expected Shortfall)",
        latex: "\\text{CVaR}_{\\alpha}(Y) = \\frac{1}{1 - \\alpha}\\int_{0}^{1 - \\alpha} Q_p(Y)\\,dp = \\mathbb{E}\\!\\left[Y \\mid Y \\le \\text{VaR}_{\\alpha}(Y)\\right]",
        explanation:
          "Computes the conditional average across all outcomes falling inside the worst $(1 - \\alpha)$ tail. Adopted in Basel III banking regulation precisely because it captures tail severity rather than stopping at a single quantile boundary.",
      },
      {
        label: "Survival / Exceedance Function",
        latex: "S(x) = \\bar{F}(x) = \\mathbb{P}(Y > x) = 1 - F(x)",
        explanation:
          "Measures the complementary cumulative probability that the random outcome exceeds any specified benchmark $x$.",
      },
    ],
    mechanisms: [
      {
        name: "Artzner's Four Axioms of Coherent Risk Measures",
        latex: "\\rho(X + Y) \\le \\rho(X) + \\rho(Y) \\quad \\text{(Subadditivity)}",
        paragraphs: [
          "Artzner, Delbaen, Eber, and Heath proved that a mathematically sound risk measure $\\rho$ must satisfy four axioms: Monotonicity (better outcomes never carry higher risk), Translation Invariance (adding sure cash $c$ reduces risk by $c$), Positive Homogeneity (scaling a position by $\\lambda > 0$ scales risk by $\\lambda$), and Subadditivity (diversifying two positions never creates more risk than holding them separately).",
          "Value at Risk can violate subadditivity on skewed or jump-prone portfolios, potentially penalizing diversification. Conditional Value at Risk satisfies all four axioms and is convex, allowing it to be minimized directly inside portfolio optimizers.",
        ],
      },
      {
        name: "Non-Parametric Empirical Order Statistics",
        paragraphs: [
          "Rather than fitting a Gaussian bell curve—which drastically underestimates extreme market crashes—Quanteon sorts the raw empirical Monte Carlo draws into order statistics $Y_{(1)} \\le \\dots \\le Y_{(N)}$ and computes quantiles and tail averages directly, faithfully preserving skewness, discontinuities, and heavy tails.",
        ],
      },
    ],
    interpretation: [
      "A wide separation between $\\text{VaR}_{\\alpha}$ and $\\text{CVaR}_{\\alpha}$ warns of a heavy left tail: when adverse events occur, their average severity is substantially worse than the VaR threshold.",
      "Because only $(1 - \\alpha)N$ samples populate the tail, estimating $\\text{CVaR}_{0.99}$ reliably requires at least $N \\ge 10{,}000$ iterations so at least $100$ tail realizations enter the average.",
    ],
    references: [
      { title: "Value at risk", url: "https://en.wikipedia.org/wiki/Value_at_risk" },
      { title: "Expected shortfall", url: "https://en.wikipedia.org/wiki/Expected_shortfall" },
      { title: "Coherent risk measure", url: "https://en.wikipedia.org/wiki/Coherent_risk_measure" },
      { title: "Order statistic", url: "https://en.wikipedia.org/wiki/Order_statistic" },
      { title: "Extreme value theory", url: "https://en.wikipedia.org/wiki/Extreme_value_theory" },
      { title: "Survival function", url: "https://en.wikipedia.org/wiki/Survival_function" },
    ],
  },

  sensitivity: {
    title: "Sensitivity Analysis — Variance Attribution & OAT",
    subtitle: "Common Random Numbers perturbation, rank correlation, and ANOVA decomposition",
    overview: [
      "Sensitivity Analysis quantifies how uncertainty in the output of a mathematical model can be attributed to individual uncertain inputs and fixed parameters. In practice, a small subset of inputs usually drives the vast majority of output variance; identifying those dominant levers directs research and risk management where it matters most.",
    ],
    flow: [
      { title: "1. Shared CRN Draws", detail: "$N$ joint realizations of all inputs", accent: "primary" },
      { title: "2. OAT Perturbation", detail: "Shift $X_j$ by $-\\delta$ and $+\\delta$", accent: "accent" },
      { title: "3. Joint Correlation", detail: "Compute Pearson $r$ & Spearman $\\rho$", accent: "secondary" },
      { title: "4. Variance Share", detail: "Normalize $r_j^2 / \\sum r_k^2$", accent: "primary" },
    ],
    equations: [
      {
        label: "Common Random Numbers (CRN) Expected OAT Delta",
        latex: "\\Delta_j^{\\pm} = \\frac{1}{N}\\sum_{i=1}^{N} \\left[f\\!\\left(X^{(i)} \\pm \\delta_j e_j\\right) - f\\!\\left(X^{(i)}\\right)\\right]",
        explanation:
          "Evaluating $f$ at a single deterministic mean point fails on discontinuous step or option-payoff models. Averaging across $N$ shared realizations $X^{(i)}$ while shifting only input $j$ by $\\pm\\delta_j$ cancels Monte Carlo noise and recovers true expected output sensitivity.",
      },
      {
        label: "Pearson Linear Correlation & Spearman Rank Correlation",
        latex: "r_{X,Y} = \\frac{\\text{Cov}(X, Y)}{\\sigma_X \\sigma_Y}, \\qquad \\rho_{X,Y} = r_{\\text{rank}(X),\\,\\text{rank}(Y)}",
        explanation:
          "Pearson $r \\in [-1, 1]$ measures linear association. Spearman $\\rho$ replaces raw values with their sorted ranks before computing correlation, making it invariant to any strictly increasing nonlinear transformation.",
      },
      {
        label: "Sobol / Hoeffding ANOVA Variance Decomposition",
        latex: "\\text{Var}(Y) = \\sum_{i} V_i + \\sum_{i < j} V_{ij} + \\dots + V_{1\\dots d}, \\qquad S_i = \\frac{\\text{Var}(\\mathbb{E}[Y \\mid X_i])}{\\text{Var}(Y)}",
        explanation:
          "Decomposes total output variance orthogonally into first-order main effects $V_i$ and multi-variable interaction terms $V_{ij}$. For approximately additive independent models, the normalized squared correlation $r_i^2 / \\sum r_k^2$ closely matches the first-order variance share $S_i$.",
      },
    ],
    mechanisms: [
      {
        name: "Positive vs. Inverse Sensitivity",
        paragraphs: [
          "The sign of $r$ and the direction of the Low/High $\\Delta$ bars indicate whether an input drives the output upward or downward. For example, in Estimating $\\pi$, increasing $x$ or $y$ moves more sample points outside the unit quarter-circle ($x^2 + y^2 > 1$), reducing the expected output—resulting in negative correlation, a positive Low-shock $\\Delta$, and a negative High-shock $\\Delta$.",
        ],
      },
      {
        name: "Diagnosing Nonlinearity with Pearson vs. Spearman",
        paragraphs: [
          "When Pearson $r$ and Spearman $\\rho$ are nearly identical, the model responds almost linearly to that variable across its domain. When $|\\rho|$ is substantially larger than $|r|$, the relationship is strongly monotonic but curved (e.g., exponential or power-law), whereas near-zero $r$ paired with large OAT swing signals a non-monotonic U-shaped or symmetric response.",
        ],
      },
    ],
    interpretation: [
      "Tornado diagrams sort variables from largest total expected swing $|\\Delta^+ - \\Delta^-|$ at the top to smallest at the bottom, immediately highlighting which assumptions deserve tighter empirical calibration.",
    ],
    references: [
      { title: "Sensitivity analysis", url: "https://en.wikipedia.org/wiki/Sensitivity_analysis" },
      { title: "Variance-based sensitivity analysis (Sobol)", url: "https://en.wikipedia.org/wiki/Variance-based_sensitivity_analysis" },
      { title: "Pearson correlation coefficient", url: "https://en.wikipedia.org/wiki/Pearson_correlation_coefficient" },
      { title: "Spearman's rank correlation coefficient", url: "https://en.wikipedia.org/wiki/Spearman%27s_rank_correlation_coefficient" },
      { title: "Tornado diagram", url: "https://en.wikipedia.org/wiki/Tornado_diagram" },
      { title: "Common random numbers (CRN)", url: "https://en.wikipedia.org/wiki/Variance_reduction#Common_random_numbers_(CRN)" },
    ],
  },

  history: {
    title: "Experiment History — Reproducibility & Effect Size",
    subtitle: "Controlled experimental comparison across archived simulation snapshots",
    overview: [
      "Rigorous computational experimentation depends on reproducibility: preserving the exact mathematical specification, sampling strategy, and PRNG seed alongside empirical summary statistics so that parameter changes can be audited and compared under controlled conditions.",
    ],
    flow: [
      { title: "1. Capture State", detail: "Model spec + summary stats", accent: "primary" },
      { title: "2. Local Archive", detail: "Persistent browser storage", accent: "accent" },
      { title: "3. Cross-Run Diff", detail: "Compare $\\mu$, $\\sigma$ & quantiles", accent: "secondary" },
      { title: "4. Reproduce", detail: "Reload exact seed & config", accent: "primary" },
    ],
    equations: [
      {
        label: "Relative Shift & Standardized Effect Size (Cohen's d)",
        latex: "\\Delta_{\\%} = \\frac{\\hat{\\mu}_B - \\hat{\\mu}_A}{|\\hat{\\mu}_A|} \\times 100\\%, \\qquad d = \\frac{\\hat{\\mu}_B - \\hat{\\mu}_A}{\\sqrt{(s_A^2 + s_B^2)/2}}",
        explanation:
          "Cohen's $d$ expresses the shift between two simulation means in units of their pooled standard deviation, distinguishing practically meaningful structural shifts from minor statistical fluctuations.",
      },
    ],
    mechanisms: [
      {
        name: "Controlled Paired Comparison via Identical Seeds",
        paragraphs: [
          "When comparing a baseline model $A$ against a modified model $B$, holding the PRNG seed constant induces positive correlation between the two estimators. Because $\\text{Var}(\\hat{\\mu}_B - \\hat{\\mu}_A) = \\text{Var}(\\hat{\\mu}_A) + \\text{Var}(\\hat{\\mu}_B) - 2\\,\\text{Cov}(\\hat{\\mu}_A, \\hat{\\mu}_B)$, shared randomness dramatically sharpens the comparison.",
        ],
      },
    ],
    interpretation: [
      "Whenever $|\\hat{\\mu}_B - \\hat{\\mu}_A| < 2\\sqrt{\\text{SE}_A^2 + \\text{SE}_B^2}$, the difference may be attributable to Monte Carlo sampling noise rather than a true change in expectation—increase $N$ to verify.",
    ],
    references: [
      { title: "Reproducibility", url: "https://en.wikipedia.org/wiki/Reproducibility" },
      { title: "Effect size", url: "https://en.wikipedia.org/wiki/Effect_size" },
      { title: "Confidence interval", url: "https://en.wikipedia.org/wiki/Confidence_interval" },
      { title: "Pseudorandom number generator", url: "https://en.wikipedia.org/wiki/Pseudorandom_number_generator" },
    ],
  },

  settings: {
    title: "Settings — Statistical Precision & Sample Size Theory",
    subtitle: "Trade-off between iteration budget N, confidence level α, and margin of error",
    overview: [
      "Baseline simulation defaults govern the trade-off between computational latency and statistical precision. Under the Central Limit Theorem, the half-width of a confidence interval around the estimated mean shrinks inversely with $\\sqrt{N}$ and grows linearly with the critical $z$-score corresponding to the chosen confidence level $\\alpha$.",
    ],
    flow: [
      { title: "1. Precision Target", detail: "Iterations $N$ & confidence $\\alpha$", accent: "primary" },
      { title: "2. Sampling Default", detail: "IID vs QMC / LHS", accent: "accent" },
      { title: "3. Persistence", detail: "Stored locally on device", accent: "secondary" },
    ],
    equations: [
      {
        label: "Minimum Sample Size for Target Margin of Error E",
        latex: "N \\ge \\left(\\frac{z_{\\alpha/2}\\,\\sigma}{E}\\right)^2, \\qquad z_{\\alpha/2} = \\Phi^{-1}\\!\\left(1 - \\frac{1 - \\alpha}{2}\\right)",
        explanation:
          "Demonstrates the quadratic cost of precision under IID sampling: shrinking the acceptable margin of error $E$ by a factor of $10$ requires $100\\times$ more simulation paths.",
      },
    ],
    mechanisms: [
      {
        name: "Confidence Level Coverage",
        paragraphs: [
          "A confidence level of $\\alpha = 95\\%$ ($z \\approx 1.960$) means that across infinitely many independent repetitions of the simulation, $95\\%$ of constructed intervals will bracket the true theoretical expectation. Raising $\\alpha$ to $99\\%$ ($z \\approx 2.576$) widens intervals by $31\\%$ to provide stronger coverage.",
        ],
      },
    ],
    interpretation: [
      "Use $N = 5{,}000$–$10{,}000$ iterations for rapid exploratory modeling, and increase to $N = 25{,}000$–$50{,}000$ when calibrating extreme $99\\%$ tail risk quantiles.",
    ],
    references: [
      { title: "Sample size determination", url: "https://en.wikipedia.org/wiki/Sample_size_determination" },
      { title: "Confidence interval", url: "https://en.wikipedia.org/wiki/Confidence_interval" },
      { title: "Standard error", url: "https://en.wikipedia.org/wiki/Standard_error" },
    ],
  },

  portfolio: {
    title: "Portfolio Optimizer — Modern Portfolio Theory & Risk Parity",
    subtitle: "Markowitz convex optimization, KKT optimality, Euler risk decomposition, and Black–Litterman",
    overview: [
      "Modern Portfolio Theory, pioneered by Harry Markowitz in 1952, formulates asset allocation as a constrained convex optimization problem. Because asset returns are imperfectly correlated, combining assets cancels part of their idiosyncratic fluctuations—allowing a portfolio to achieve strictly lower volatility than the weighted average of its individual constituents.",
      "Quanteon solves for Minimum Variance, Maximum Sharpe Ratio, Equal Risk Contribution (Risk Parity), Hierarchical Risk Parity, and Black–Litterman equilibrium portfolios while tracing the complete Efficient Frontier.",
    ],
    flow: [
      { title: "1. Return & Risk Inputs", detail: "Expected $\\boldsymbol{\\mu}$ & covariance $\\boldsymbol{\\Sigma}$", accent: "primary" },
      { title: "2. Convex Solver", detail: "MVO, MinVar, Max Sharpe, ERC", accent: "accent" },
      { title: "3. Constraints", detail: "$\\sum w_i = 1, \\; w_i \\ge 0$", accent: "secondary" },
      { title: "4. Frontier & Attribution", detail: "Optimal curve & risk share", accent: "primary" },
    ],
    equations: [
      {
        label: "Portfolio Expected Return & Quadratic Variance",
        latex: "\\mu_p = \\mathbf{w}^\\top \\boldsymbol{\\mu}, \\qquad \\sigma_p^2 = \\mathbf{w}^\\top \\boldsymbol{\\Sigma} \\mathbf{w} = \\sum_{i=1}^{n} w_i^2 \\sigma_i^2 + \\sum_{i \\ne j} w_i w_j \\rho_{ij} \\sigma_i \\sigma_j",
        explanation:
          "The off-diagonal terms $w_i w_j \\rho_{ij} \\sigma_i \\sigma_j$ capture diversification mathematically: whenever pairwise correlation $\\rho_{ij} < 1$, total portfolio variance falls below the weighted sum of standalone variances.",
      },
      {
        label: "Sharpe Ratio & Markowitz Lagrangian",
        latex: "\\text{SR} = \\frac{\\mu_p - r_f}{\\sigma_p}, \\qquad \\mathcal{L}(\\mathbf{w}, \\lambda_1, \\lambda_2) = \\frac{1}{2}\\mathbf{w}^\\top\\boldsymbol{\\Sigma}\\mathbf{w} - \\lambda_1(\\mathbf{w}^\\top\\boldsymbol{\\mu} - \\mu^*) - \\lambda_2(\\mathbf{w}^\\top\\mathbf{1} - 1)",
        explanation:
          "Maximizing the Sharpe ratio identifies the tangency portfolio on the Efficient Frontier where the Capital Allocation Line drawn from the risk-free rate $r_f$ achieves its maximum slope.",
      },
      {
        label: "Euler's Homogeneous Theorem & Risk Parity (ERC)",
        latex: "\\sigma_p(\\mathbf{w}) = \\sum_{i=1}^{n} w_i \\frac{\\partial \\sigma_p}{\\partial w_i} = \\sum_{i=1}^{n} \\text{RC}_i, \\qquad \\text{RC}_i = w_i \\frac{(\\boldsymbol{\\Sigma}\\mathbf{w})_i}{\\sigma_p} = \\frac{\\sigma_p}{n}",
        explanation:
          "Because $\\sigma_p(\\lambda\\mathbf{w}) = \\lambda\\sigma_p(\\mathbf{w})$ is positively homogeneous of degree $1$, Euler's theorem decomposes total volatility additively into exact per-asset risk contributions $\\text{RC}_i$.",
      },
    ],
    mechanisms: [
      {
        name: "KKT Active-Set & Simplex Projection",
        paragraphs: [
          "When short-selling is disallowed ($w_i \\ge 0$) and capital must sum to $100\\%$ ($\\sum w_i = 1$), the unconstrained matrix inverse solution is no longer valid. Quanteon enforces inequality bounds through Karush–Kuhn–Tucker (KKT) optimality conditions and Euclidean simplex projection, ensuring every optimal weight vector is strictly feasible.",
        ],
      },
      {
        name: "Black–Litterman Bayesian Equilibrium",
        latex: "\\boldsymbol{\\mu}_{\\text{BL}} = \\big[(\\tau\\boldsymbol{\\Sigma})^{-1} + P^\\top \\Omega^{-1} P\\big]^{-1}\\big[(\\tau\\boldsymbol{\\Sigma})^{-1}\\boldsymbol{\\Pi} + P^\\top \\Omega^{-1} Q\\big]",
        paragraphs: [
          "Classical Mean-Variance Optimization is notoriously sensitive to small estimation errors in expected returns $\\boldsymbol{\\mu}$, often producing extreme concentrated weights. The Black–Litterman model applies Bayesian inference to blend reverse-optimized market equilibrium returns $\\boldsymbol{\\Pi}$ with explicit investor views $(P, Q)$ weighted by view uncertainty $\\Omega$, producing stable, intuitive allocations.",
        ],
      },
    ],
    interpretation: [
      "Any portfolio lying strictly below the Efficient Frontier is mathematically dominated by an alternative weight vector offering higher expected return for the same risk or lower risk for the same expected return.",
      "A Diversification Ratio ($\\sum w_i \\sigma_i / \\sigma_p$) well above $1.0$ confirms that low cross-asset correlations are actively dampening portfolio drawdowns.",
    ],
    references: [
      { title: "Modern portfolio theory", url: "https://en.wikipedia.org/wiki/Modern_portfolio_theory" },
      { title: "Efficient frontier", url: "https://en.wikipedia.org/wiki/Efficient_frontier" },
      { title: "Sharpe ratio", url: "https://en.wikipedia.org/wiki/Sharpe_ratio" },
      { title: "Risk parity", url: "https://en.wikipedia.org/wiki/Risk_parity" },
      { title: "Karush–Kuhn–Tucker conditions", url: "https://en.wikipedia.org/wiki/Karush%E2%80%93Kuhn%E2%80%93Tucker_conditions" },
      { title: "Euler's homogeneous function theorem", url: "https://en.wikipedia.org/wiki/Homogeneous_function#Euler's_theorem" },
      { title: "Black–Litterman model", url: "https://en.wikipedia.org/wiki/Black%E2%80%93Litterman_model" },
    ],
  },

  backtest: {
    title: "Backtesting — Event-Driven Replay & Market Microstructure",
    subtitle: "Discrete-event simulation, order-book matching, Almgren–Chriss impact, and validation",
    overview: [
      "Backtesting evaluates a systematic trading rule on historical or synthetic price data under realistic market microstructure constraints—commissions, bid-ask spreads, partial fills, and price impact. To prevent look-ahead bias (accidentally using future prices to make past decisions), Quanteon uses an event-driven discrete-event architecture backed by an $\\mathcal{O}(\\log N)$ binary min-heap that processes market bars, signals, orders, and fills in strict chronological order.",
    ],
    flow: [
      { title: "1. Event Queue", detail: "$\\mathcal{O}(\\log N)$ binary min-heap", accent: "primary" },
      { title: "2. Strategy Logic", detail: "Signal generation on past bars", accent: "accent" },
      { title: "3. OrderBook & Impact", detail: "Price-time matching & slippage", accent: "secondary" },
      { title: "4. Performance Audit", detail: "Equity, Sharpe & Max Drawdown", accent: "primary" },
    ],
    equations: [
      {
        label: "Maximum Drawdown (Peak-to-Trough Decline)",
        latex: "\\text{MDD} = \\max_{t} \\left(\\frac{\\max_{s \\le t} E_s - E_t}{\\max_{s \\le t} E_s}\\right)",
        explanation:
          "Measures the worst cumulative percentage loss from any running equity high-water mark $E_s$ to a subsequent trough $E_t$.",
      },
      {
        label: "Almgren–Chriss Optimal Liquidation Trajectory",
        latex: "\\min_{\\{n_k\\}} \\Big(\\mathbb{E}[\\text{IS}] + \\lambda \\cdot \\text{Var}[\\text{IS}]\\Big), \\qquad x(t) = X\\,\\frac{\\sinh(\\kappa(T - t))}{\\sinh(\\kappa T)}",
        explanation:
          "Balances two competing costs when liquidating $X$ shares over horizon $T$: trading rapidly incurs steep temporary market impact (slippage), whereas trading slowly exposes remaining inventory to adverse price volatility. Increasing risk aversion $\\lambda$ raises $\\kappa$, front-loading execution.",
      },
    ],
    mechanisms: [
      {
        name: "Price-Time Priority Limit Order Book (LOB)",
        paragraphs: [
          "Incoming aggressive orders match against resting limit orders strictly by best price first and earliest arrival timestamp second (FIFO). Large orders sweep through multiple depth levels, producing realistic volume-weighted fill prices and partial-fill behavior rather than idealized midpoint execution.",
        ],
      },
      {
        name: "Walk-Forward & Purged K-Fold Validation",
        paragraphs: [
          "Standard K-Fold cross-validation leaks serial correlation in financial time series because adjacent bars overlap in information. Walk-forward validation trains strictly on past rolling windows and evaluates out-of-sample, while Purged K-Fold removes overlapping embargo intervals around every train/test boundary to prevent overfitting.",
        ],
      },
    ],
    interpretation: [
      "Always compare gross strategy return against net return after transaction costs and slippage: high-turnover strategies frequently show strong gross alpha yet turn negative under realistic market impact.",
    ],
    references: [
      { title: "Backtesting", url: "https://en.wikipedia.org/wiki/Backtesting" },
      { title: "Discrete-event simulation", url: "https://en.wikipedia.org/wiki/Discrete-event_simulation" },
      { title: "Order book", url: "https://en.wikipedia.org/wiki/Order_book" },
      { title: "Market impact", url: "https://en.wikipedia.org/wiki/Market_impact" },
      { title: "Drawdown (economics)", url: "https://en.wikipedia.org/wiki/Drawdown_(economics)" },
      { title: "Slippage (finance)", url: "https://en.wikipedia.org/wiki/Slippage_(finance)" },
      { title: "Cross-validation (statistics)", url: "https://en.wikipedia.org/wiki/Cross-validation_(statistics)" },
    ],
  },

  data: {
    title: "Market Data Fabric — Stochastic Price Processes & Features",
    subtitle: "GBM, Heston, Merton jump-diffusion, Hawkes arrivals, and point-in-time features",
    overview: [
      "Empirical financial time series exhibit stylized facts—heavy tails, volatility clustering, leverage effects (volatility spiking when prices drop), and bursty order arrivals—that simple constant-volatility models fail to capture. Market Data Fabric combines live OHLCV exchange feeds with continuous-time Stochastic Differential Equations (SDEs) and a point-in-time FeatureStore.",
    ],
    flow: [
      { title: "1. Market Feed / SDE", detail: "Live REST or GBM/Heston/Merton", accent: "primary" },
      { title: "2. Bar Normalization", detail: "Time-ordered OHLCV series", accent: "accent" },
      { title: "3. FeatureStore", detail: "Rolling VWAP, RSI & Realized Vol", accent: "secondary" },
      { title: "4. Signal Inspection", detail: "Price, Volume & Momentum", accent: "primary" },
    ],
    equations: [
      {
        label: "Merton Jump-Diffusion & GBM SDE",
        latex: "\\frac{dS_t}{S_t} = \\mu\\,dt + \\sigma\\,dW_t + (J - 1)\\,dN_t",
        explanation:
          "Combines continuous drift $\\mu\\,dt$ and Gaussian diffusion $\\sigma\\,dW_t$ with a compound Poisson jump process $dN_t$ (intensity $\\lambda$) that introduces sudden discontinuous price gaps.",
      },
      {
        label: "Heston Stochastic Volatility & Hawkes Tick Intensity",
        latex: "dv_t = \\kappa(\\theta - v_t)\\,dt + \\xi\\sqrt{v_t}\\,dW_t^{(v)}, \\qquad \\lambda(t) = \\mu + \\sum_{t_i < t} \\alpha e^{-\\beta(t - t_i)}",
        explanation:
          "In Heston's model, instantaneous variance $v_t$ mean-reverts toward $\\theta$ at speed $\\kappa$ with negative correlation $\\rho < 0$ to price shocks. In a Hawkes self-exciting point process, every arriving trade temporarily boosts future arrival intensity $\\lambda(t)$, decaying exponentially at rate $\\beta$.",
      },
      {
        label: "VWAP, RSI(14) & Annualized Realized Volatility",
        latex: "\\text{VWAP} = \\frac{\\sum P_i V_i}{\\sum V_i}, \\qquad \\text{RSI} = 100 - \\frac{100}{1 + \\text{RS}}, \\qquad \\hat{\\sigma}_{\\text{ann}} = \\sqrt{252}\\,\\text{SD}(r_t)",
        explanation:
          "VWAP weights prices by traded volume; RSI normalizes the ratio of 14-day average gains to losses onto $[0, 100]$; realized volatility scales daily log-return standard deviation by $\\sqrt{252}$ trading days per year.",
      },
    ],
    mechanisms: [
      {
        name: "Point-in-Time Feature Integrity",
        paragraphs: [
          "Every rolling feature in the FeatureStore is computed exclusively from trailing observations $[t - w + 1, t]$. Enforcing strict causality guarantees that indicators such as VWAP(14), RSI(14), and Realized Volatility never leak future prices into historical backtests.",
        ],
      },
    ],
    interpretation: [
      "Prices holding persistently above VWAP(14) on strong volume indicate net institutional accumulation; RSI above $70$ or below $30$ flags stretched upward or downward momentum extremes.",
    ],
    references: [
      { title: "Geometric Brownian motion", url: "https://en.wikipedia.org/wiki/Geometric_Brownian_motion" },
      { title: "Heston model", url: "https://en.wikipedia.org/wiki/Heston_model" },
      { title: "Jump diffusion", url: "https://en.wikipedia.org/wiki/Jump_diffusion" },
      { title: "Hawkes process", url: "https://en.wikipedia.org/wiki/Hawkes_process" },
      { title: "Volume-weighted average price", url: "https://en.wikipedia.org/wiki/Volume-weighted_average_price" },
      { title: "Relative strength index", url: "https://en.wikipedia.org/wiki/Relative_strength_index" },
      { title: "Volatility (finance)", url: "https://en.wikipedia.org/wiki/Volatility_(finance)" },
    ],
  },

  research: {
    title: "Research Lab — Frontier Quantitative Theory",
    subtitle: "Rough volatility, path signatures, neural operators, QUBO annealing, and causal inference",
    overview: [
      "Modern quantitative research moves beyond classical Markovian diffusion and linear correlation into fractional stochastic calculus, rough path geometry, operator learning, quantum-inspired combinatorial optimization, and structural causal inference.",
    ],
    flow: [
      { title: "1. Mathematical Model", detail: "Rough Vol / Sig / FNO / QUBO / Causal", accent: "primary" },
      { title: "2. Discretization", detail: "Markovian lift / Spectral / Annealing", accent: "accent" },
      { title: "3. Solver Execution", detail: "Deterministic seeded computation", accent: "secondary" },
      { title: "4. Structural Output", detail: "Trajectories, energy & DAG effects", accent: "primary" },
    ],
    equations: [
      {
        label: "Rough Bergomi Volterra Kernel (Hurst Exponent H < 0.5)",
        latex: "v_t = v_0 \\exp\\!\\left(\\eta \\int_0^t (t - s)^{H - 1/2} dW_s - \\frac{1}{2}\\eta^2 t^{2H}\\right)",
        explanation:
          "Empirical realized volatility exhibits much rougher sample paths than standard Brownian motion ($H = 0.5$), typically matching Hurst exponent $H \\approx 0.1$. A spectral sum of exponential factors lifts this non-Markovian Volterra kernel into a fast $\\mathcal{O}(N)$ Markovian system.",
      },
      {
        label: "Truncated Path Signature & Signature MMD",
        latex: "S(X)_{0,T}^{(k)} = \\int_{0 < t_1 < \\dots < t_k < T} dX_{t_1} \\otimes \\dots \\otimes dX_{t_k}",
        explanation:
          "By Chen's identity in rough path theory, iterated integrals form a universal feature map capturing the exact geometric ordering and lead-lag structure of a path. Maximum Mean Discrepancy (MMD) in signature space measures distributional distance between two stochastic processes.",
      },
      {
        label: "QUBO Energy & Double/Debiased Machine Learning (DML)",
        latex: "E(\\mathbf{x}) = \\mathbf{x}^\\top Q \\mathbf{x}, \\qquad \\hat{\\theta}_{\\text{DML}} = \\frac{\\sum \\tilde{T}_i \\tilde{Y}_i}{\\sum \\tilde{T}_i^2}",
        explanation:
          "Simulated Quantum Annealing uses Suzuki–Trotter path-integral replicas to tunnel across energy barriers in NP-hard binary QUBO problems ($x_i \\in \\{0, 1\\}$). DML applies Neyman orthogonality to residualized treatment $\\tilde{T}$ and outcome $\\tilde{Y}$ to isolate unbiased causal effects in the presence of confounders.",
      },
    ],
    mechanisms: [
      {
        name: "Fourier Neural Operators (FNO) & Martingale Neural SDEs",
        paragraphs: [
          "Fourier Neural Operators lift functions into frequency space via Fast Fourier Transforms, apply learned spectral weight matrices to global modes, and transform back—learning resolution-invariant PDE solution operators. Martingale Neural SDEs parameterize drift and diffusion with neural networks while enforcing risk-neutral no-arbitrage martingale constraints.",
        ],
      },
      {
        name: "Adaptive Stress Hurst Exponent",
        paragraphs: [
          "Allows the roughness parameter $H(v_t)$ to decline dynamically whenever instantaneous variance rises, reproducing the empirical roughening of volatility observed during market liquidity crises.",
        ],
      },
    ],
    interpretation: [
      "A declining QUBO energy curve confirms that the annealing schedule is escaping local minima toward lower-energy combinatorial solutions; directed edges in the Causal DAG estimate directional cause-and-effect rather than symmetric correlation.",
    ],
    references: [
      { title: "Fractional Brownian motion", url: "https://en.wikipedia.org/wiki/Fractional_Brownian_motion" },
      { title: "Hurst exponent", url: "https://en.wikipedia.org/wiki/Hurst_exponent" },
      { title: "Rough path", url: "https://en.wikipedia.org/wiki/Rough_path" },
      { title: "Kernel embedding of distributions (MMD)", url: "https://en.wikipedia.org/wiki/Kernel_embedding_of_distributions" },
      { title: "Neural operators", url: "https://en.wikipedia.org/wiki/Neural_operators" },
      { title: "QUBO", url: "https://en.wikipedia.org/wiki/Quadratic_unconstrained_binary_optimization" },
      { title: "Quantum annealing", url: "https://en.wikipedia.org/wiki/Quantum_annealing" },
      { title: "Causal graph", url: "https://en.wikipedia.org/wiki/Causal_graph" },
      { title: "Double/debiased machine learning", url: "https://en.wikipedia.org/wiki/Double/debiased_machine_learning" },
    ],
  },

  compute: {
    title: "GPU & Compute — Parallel Stochastic Kernels",
    subtitle: "Embarrassingly parallel path generation, Itô's lemma, and Euler–Maruyama discretization",
    overview: [
      "Monte Carlo path simulation is embarrassingly parallel: every simulated trajectory evolves independently from its own random number stream with zero inter-path communication until final statistical reduction. Mapping paths across parallel compute workgroups or vectorized typed-array loops allows tens of thousands of multi-step trajectories to be evaluated in milliseconds.",
    ],
    flow: [
      { title: "1. Grid Planning", detail: "Workgroups $= \\lceil N / 64 \\rceil$", accent: "primary" },
      { title: "2. Parallel RNG", detail: "Independent Gaussian $Z_{i,t}$", accent: "accent" },
      { title: "3. SDE Stepping", detail: "Evolve $S_0 \\to S_T$ over $T$ steps", accent: "secondary" },
      { title: "4. Reduction", detail: "Mean, StdDev & terminal histogram", accent: "primary" },
    ],
    equations: [
      {
        label: "Itô's Lemma & Exact Log-Normal GBM Step",
        latex: "d(\\ln S_t) = \\left(\\mu - \\frac{1}{2}\\sigma^2\\right)dt + \\sigma\\,dW_t \\implies S_{t+\\Delta t} = S_t \\exp\\!\\left(\\left(\\mu - \\frac{1}{2}\\sigma^2\\right)\\Delta t + \\sigma\\sqrt{\\Delta t}\\,Z\\right)",
        explanation:
          "Because $(dW_t)^2 = dt$ in Itô stochastic calculus, applying the chain rule to $\\ln S_t$ introduces the $-\\frac{1}{2}\\sigma^2$ convexity correction. Without this term, exponentiating a Brownian walk would drift upward artificially.",
      },
      {
        label: "Theoretical Terminal Expectation & Throughput",
        latex: "\\mathbb{E}[S_T] = S_0 e^{\\mu T}, \\qquad \\text{Throughput} = \\frac{N_{\\text{paths}}}{t_{\\text{elapsed}}}",
        explanation:
          "Starting from $S_0 = 100$ with drift $\\mu = 6\\%$ over $50$ trading days ($T = 50/252 \\approx 0.198\\text{ yr}$), the theoretical mean is $100\\,e^{0.06 \\times 0.198} \\approx 101.20$ regardless of volatility $\\sigma$, while terminal variance grows with $e^{\\sigma^2 T} - 1$.",
      },
    ],
    mechanisms: [
      {
        name: "Exact Log-Space vs. Euler–Maruyama Discretization",
        paragraphs: [
          "Geometric Brownian Motion admits an exact discrete transition in log-price space with zero time-step bias for any $\\Delta t$. Multi-factor stochastic volatility processes such as Heston lack simple closed-form transitions and therefore use Euler–Maruyama time stepping with full truncation ($\\max(v_t, 0)$) to prevent negative variance.",
        ],
      },
      {
        name: "Workgroup Dispatch & Vectorized Typed-Array Fallback",
        paragraphs: [
          "The dispatch planner organizes $N$ paths into 64-thread workgroups for WebGPU execution. When compiled WGSL shaders are not bundled or hardware WebGPU is unavailable, execution falls back seamlessly to a zero-allocation `Float32Array` CPU kernel using Mulberry32 and Box–Muller Gaussian draws.",
        ],
      },
    ],
    interpretation: [
      "The Kernel Terminal Value Distribution forms a right-skewed Log-Normal bell curve centered near $S_0 e^{\\mu T} \\approx 101.2$. Raising volatility $\\sigma$ widens the distribution and elongates its right tail while keeping the theoretical mean anchored.",
    ],
    references: [
      { title: "Embarrassingly parallel", url: "https://en.wikipedia.org/wiki/Embarrassingly_parallel" },
      { title: "Itô's lemma", url: "https://en.wikipedia.org/wiki/It%C3%B4%27s_lemma" },
      { title: "Euler–Maruyama method", url: "https://en.wikipedia.org/wiki/Euler%E2%80%93Maruyama_method" },
      { title: "WebGPU", url: "https://en.wikipedia.org/wiki/WebGPU" },
      { title: "GPGPU", url: "https://en.wikipedia.org/wiki/General-purpose_computing_on_graphics_processing_units" },
    ],
  },
};

const FlowDiagram: React.FC<{ steps: FlowStep[] }> = ({ steps }) => (
  <div className="rounded-2xl border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-bg-input)_85%,transparent)] p-4">
    <div className="mb-3 flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
      <GitBranch className="h-3.5 w-3.5" />
      Algorithmic Process Flow
    </div>
    <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2">
      {steps.map((step, idx) => {
        const colorVar =
          step.accent === "secondary"
            ? "var(--q-secondary)"
            : step.accent === "accent"
              ? "var(--q-accent)"
              : "var(--q-primary)";
        return (
          <React.Fragment key={step.title}>
            <div
              className="flex-1 rounded-xl border px-3 py-2.5 text-left transition-all"
              style={{
                borderColor: `color-mix(in srgb, ${colorVar} 45%, transparent)`,
                background: `color-mix(in srgb, ${colorVar} 10%, var(--q-bg-card))`,
                boxShadow: `0 0 18px -8px ${colorVar}`,
              }}
            >
              <div className="text-xs font-bold" style={{ color: colorVar }}>
                {step.title}
              </div>
              <div className="mt-0.5 text-[11px] text-[var(--q-text-muted)]">
                <RichMathText text={step.detail} />
              </div>
            </div>
            {idx < steps.length - 1 && (
              <div className="flex items-center justify-center shrink-0">
                <ArrowRight className="h-4 w-4 rotate-90 sm:rotate-0 text-[var(--q-primary)]" />
              </div>
            )}
          </React.Fragment>
        );
      })}
    </div>
  </div>
);

export const PageGuideModal: React.FC<{
  open: boolean;
  onClose: () => void;
  activeView: string;
}> = ({ open, onClose, activeView }) => {
  const guide = PAGE_GUIDES[activeView] ?? PAGE_GUIDES.overview!;

  return (
    <FloatingModal
      open={open}
      onClose={onClose}
      title={guide.title}
      subtitle={guide.subtitle}
      maxWidth="max-w-3xl"
      footer={
        <div className="flex w-full flex-wrap items-center justify-between gap-2">
          <a
            href={DOCS_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 text-xs font-semibold text-[var(--q-primary)] hover:underline"
          >
            <BookOpen className="h-3.5 w-3.5" />
            Full Scientific Documentation
            <ExternalLink className="h-3 w-3" />
          </a>
          <NeonButton size="sm" onClick={onClose}>
            Close
          </NeonButton>
        </div>
      }
    >
      <div className="flex flex-col gap-5 text-xs sm:text-sm leading-relaxed">
        {/* Conceptual Overview */}
        <section className="flex flex-col gap-2.5">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
            <Sparkles className="h-3.5 w-3.5" />
            Mathematical Purpose & Theoretical Foundations
          </div>
          {guide.overview.map((para, i) => (
            <p key={i} className="text-[var(--q-text)]/90 text-xs sm:text-[13px] leading-relaxed">
              <RichMathText text={para} />
            </p>
          ))}
        </section>

        {/* Visual Algorithmic Flow Diagram */}
        <FlowDiagram steps={guide.flow} />

        {/* Mathematical Formulation */}
        <section className="flex flex-col gap-3">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-accent)]">
            <Sigma className="h-3.5 w-3.5" />
            Mathematical Formulation
          </div>
          {guide.equations.map((eq) => (
            <div
              key={eq.label}
              className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-3.5"
            >
              <div className="text-xs font-semibold text-[var(--q-text)]">
                {eq.label}
              </div>
              <div className="my-2 overflow-x-auto rounded-lg border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-primary)_5%,var(--q-bg))] px-3 py-2 text-center">
                <LatexRender latex={eq.latex} displayMode />
              </div>
              <p className="text-[12px] leading-relaxed text-[var(--q-text-muted)]">
                <RichMathText text={eq.explanation} />
              </p>
            </div>
          ))}
        </section>

        {/* Algorithms & Theoretical Basis */}
        <section className="flex flex-col gap-2.5">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-secondary)]">
            <Cpu className="h-3.5 w-3.5" />
            Algorithms & Theoretical Basis
          </div>
          <div className="grid grid-cols-1 gap-3">
            {guide.mechanisms.map((mech, idx) => (
              <motion.div
                key={mech.name}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: Math.min(idx * 0.04, 0.25), duration: 0.2 }}
                className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-4 py-3"
              >
                <div className="text-xs font-semibold text-[var(--q-primary)]">
                  {mech.name}
                </div>
                {mech.latex && (
                  <div className="my-2 overflow-x-auto rounded-lg border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-primary)_5%,var(--q-bg))] px-2.5 py-1.5 text-center">
                    <LatexRender latex={mech.latex} displayMode />
                  </div>
                )}
                <div className="mt-1.5 flex flex-col gap-2">
                  {mech.paragraphs.map((p, pIdx) => (
                    <p
                      key={pIdx}
                      className="text-[12px] leading-relaxed text-[var(--q-text-muted)]"
                    >
                      <RichMathText text={p} />
                    </p>
                  ))}
                </div>
              </motion.div>
            ))}
          </div>
        </section>

        {/* Scientific Interpretation */}
        <section className="flex flex-col gap-2">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
            <BookOpen className="h-3.5 w-3.5" />
            Interpreting the Results
          </div>
          <ul className="list-disc pl-5 space-y-1.5 text-[12px] leading-relaxed text-[var(--q-text-muted)]">
            {guide.interpretation.map((tip, i) => (
              <li key={i}>
                <RichMathText text={tip} />
              </li>
            ))}
          </ul>
        </section>

        {/* Wikipedia Theoretical Sources */}
        <section className="flex flex-col gap-2 border-t border-[var(--q-border)] pt-4">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-text-muted)]">
            <Library className="h-3.5 w-3.5 text-[var(--q-primary)]" />
            Wikipedia References & Further Reading
          </div>
          <div className="flex flex-wrap gap-2">
            {guide.references.map((ref) => (
              <a
                key={ref.url}
                href={ref.url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-2.5 py-1 text-[11px] font-medium text-[var(--q-text)] hover:border-[var(--q-primary)] hover:text-[var(--q-primary)] transition-colors"
              >
                <span>{ref.title}</span>
                <ExternalLink className="h-2.5 w-2.5 opacity-70" />
              </a>
            ))}
          </div>
        </section>
      </div>
    </FloatingModal>
  );
};
