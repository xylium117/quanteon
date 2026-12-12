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
} from "lucide-react";
import { FloatingModal, NeonButton } from "./GlassPrimitives";
import { LatexRender } from "./LatexFormulaBuilder";

export const DOCS_URL = "https://xylium117.github.io/quanteon/";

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
  detail: string;
}

interface PageGuideSpec {
  title: string;
  subtitle: string;
  overview: string[];
  flow: FlowStep[];
  equations: EquationBlock[];
  mechanisms: MechanismBlock[];
  interpretation: string[];
}

const PAGE_GUIDES: Record<string, PageGuideSpec> = {
  overview: {
    title: "Overview — Quantitative Engine Architecture",
    subtitle: "How stochastic simulation, statistical inference, and optimization work together",
    overview: [
      "Real-world quantities—such as asset prices, engineering tolerances, or project durations—are governed by uncertainty rather than fixed constants. Rather than solving for a single point estimate, Quanteon models each uncertain input as a probability distribution and propagates that uncertainty through mathematical equations to obtain a full distribution of possible outcomes.",
      "Running Simulate executes the active stochastic model via Monte Carlo integration: the engine draws thousands of pseudo-random or quasi-random realizations, evaluates every equation in dependency order, and computes descriptive moments, confidence intervals, and tail risk measures from the resulting sample.",
    ],
    flow: [
      { title: "1. Probabilistic Model", detail: "Inputs X ~ P(θ) & formulas f(X)", accent: "primary" },
      { title: "2. Random Sampling", detail: "Xoshiro128** / QMC draws", accent: "accent" },
      { title: "3. Online Moments", detail: "Welford mean, variance, quantiles", accent: "secondary" },
      { title: "4. Decision Analytics", detail: "Risk, sensitivity & allocation", accent: "primary" },
    ],
    equations: [
      {
        label: "Sample Mean (Unbiased Estimator of Expectation)",
        latex: "\\bar{Y} = \\frac{1}{N} \\sum_{i=1}^{N} Y_i",
        explanation:
          "Average of all N simulated outcomes Y_1, ..., Y_N. By the Law of Large Numbers, this sample average converges to the true mathematical expectation E[Y] as N grows.",
      },
      {
        label: "Welford Online Variance & Standard Deviation",
        latex: "s = \\sqrt{\\frac{1}{N - 1} \\sum_{i=1}^{N} (Y_i - \\bar{Y})^2}",
        explanation:
          "Computed incrementally via Welford's numerically stable recurrence so millions of samples can be accumulated without floating-point catastrophic cancellation.",
      },
    ],
    mechanisms: [
      {
        name: "Monte Carlo Execution Pipeline",
        detail:
          "When Simulate is triggered, the engine first topologically sorts all model equations into a Directed Acyclic Graph (DAG) so dependencies are evaluated before expressions that reference them. It then processes iterations in chunks, transforming uniform draws u ∈ [0, 1) into each variable's target distribution (e.g., Normal via Box-Muller, Gamma via Marsaglia-Tsang, Triangular via inverse CDF).",
      },
      {
        name: "Deterministic Reproducibility (Seeded PRNG)",
        detail:
          "Every simulation is driven by a seeded Xoshiro128** pseudo-random number generator initialized via SplitMix32. Given the same integer seed, the exact same sequence of 53-bit IEEE-754 uniform numbers is produced, ensuring scientific reproducibility.",
      },
    ],
    interpretation: [
      "Always inspect the Sample Mean alongside the Standard Deviation and P5–P95 interval: two models can share the exact same average while having vastly different downside exposure.",
      "Skewness measures asymmetry (positive skew implies a long right tail; negative skew implies rare large losses), while excess kurtosis measures tail heaviness relative to a bell curve.",
    ],
  },

  studio: {
    title: "Simulation Studio — Monte Carlo Methodology",
    subtitle: "Random sampling strategies, expression evaluation, and numerical convergence",
    overview: [
      "Monte Carlo simulation estimates the distribution of a function Y = f(X_1, ..., X_d) when an exact analytical integral is difficult or impossible to compute by hand. By repeatedly sampling the random inputs and evaluating f(X), the empirical distribution of outputs approximates the true probability law of Y.",
      "You can analyze classic quantitative benchmarks or define custom models with arbitrary stochastic inputs, fixed constants, and nested mathematical expressions.",
    ],
    flow: [
      { title: "1. Variable Distributions", detail: "X_j ~ D_j(θ_j) for j = 1..d", accent: "primary" },
      { title: "2. Variance Reduction", detail: "IID, LHS, Antithetic, Sobol", accent: "accent" },
      { title: "3. AST Evaluation", detail: "Topological formula solver", accent: "secondary" },
      { title: "4. Statistical Summary", detail: "Histogram, CDF & CI bands", accent: "primary" },
    ],
    equations: [
      {
        label: "Monte Carlo Integration Estimator",
        latex: "\\hat{\\mu}_N = \\frac{1}{N} \\sum_{i=1}^{N} f\\!\\left(X^{(i)}\\right) \\xrightarrow{N \\to \\infty} \\mathbb{E}[f(X)] = \\int f(x)\\,p(x)\\,dx",
        explanation:
          "Replaces a high-dimensional integral with a finite sample average over N independent or low-discrepancy realizations.",
      },
      {
        label: "Convergence Rate & 95% Confidence Interval",
        latex: "\\text{SE} = \\frac{s}{\\sqrt{N}}, \\qquad \\text{CI}_{95\\%} = \\hat{\\mu}_N \\pm 1.96\\,\\text{SE}",
        explanation:
          "Under standard IID sampling, estimation error shrinks at rate O(1 / √N): quadrupling N cuts error in half. Quasi-Monte Carlo sequences achieve near O((log N)^d / N) convergence on smooth functions.",
      },
    ],
    mechanisms: [
      {
        name: "1. Standard Monte Carlo (IID Pseudo-Random Sampling)",
        latex: "\\text{Var}(\\hat{\\mu}_N) = \\frac{\\sigma^2}{N}, \\qquad \\text{Error} = \\mathcal{O}\\!\\left(N^{-1/2}\\right)",
        detail:
          "Draws independent, identically distributed (IID) points uniformly across [0, 1)^d using Xoshiro128**. Its convergence rate O(1/√N) is completely independent of dimension d, avoiding the curse of dimensionality, though random clustering creates empty gaps and noisy variance.",
      },
      {
        name: "2. Stratified Sampling",
        latex: "\\text{Var}(\\hat{\\mu}_{\\text{strat}}) = \\sum_{k=1}^{K} \\frac{w_k^2\\,\\sigma_k^2}{n_k} \\le \\text{Var}(\\hat{\\mu}_{\\text{IID}})",
        detail:
          "Partitions the probability domain into K mutually exclusive strata of weight w_k and forces proportional draws inside each stratum. By the Law of Total Variance, this eliminates between-stratum variance completely, guaranteeing variance is never worse than IID.",
      },
      {
        name: "3. Latin Hypercube Sampling (LHS)",
        latex: "U_{i,j} = \\frac{\\pi_j(i) - 1 + \\xi_{i,j}}{N}, \\quad \\xi_{i,j} \\sim \\mathcal{U}(0, 1)",
        detail:
          "Divides each input dimension j into N equal-probability intervals and assigns a random permutation π_j so every 1D projection contains exactly one sample per interval. Achieves full marginal space-filling in arbitrary dimensions without exponential stratum explosion.",
      },
      {
        name: "4. Antithetic Variates",
        latex: "\\hat{\\mu}_{\\text{anti}} = \\frac{1}{2}\\big(f(U) + f(1 - U)\\big), \\quad \\text{Var}(\\hat{\\mu}_{\\text{anti}}) = \\frac{1}{2}\\big(\\text{Var}(f) + \\text{Cov}(f(U), f(1-U))\\big)",
        detail:
          "Pairs every uniform draw U with its mirror 1 − U. Whenever f is monotonic, f(U) and f(1 − U) are negatively correlated (Cov < 0), canceling out a large fraction of sampling noise at zero extra computational cost.",
      },
      {
        name: "5. Importance Sampling (Rare-Event Tilt)",
        latex: "\\mathbb{E}_p[f(X)] = \\int f(x)\\,\\frac{p(x)}{q(x)}\\,q(x)\\,dx = \\mathbb{E}_q\\!\\left[f(X)\\,w(X)\\right]",
        detail:
          "Samples from an alternative proposal distribution q(x) concentrated in high-impact or rare-event tail regions, then multiplies each outcome by the likelihood ratio weight w(x) = p(x)/q(x) to remain mathematically unbiased while dramatically reducing tail variance.",
      },
      {
        name: "6. Quasi-Monte Carlo (Sobol, Halton, Faure) & Koksma-Hlawka",
        latex: "\\left|\\frac{1}{N}\\sum_{i=1}^{N} f(x_i) - \\int_{[0,1]^d} f(x)\\,dx\\right| \\le V_{\\text{HK}}(f)\\,D_N^*(x_1, \\dots, x_N) = \\mathcal{O}\\!\\left(\\frac{(\\log N)^d}{N}\\right)",
        detail:
          "Replaces random numbers with deterministic low-discrepancy sequences (Sobol direction numbers, Halton prime-radical inverses, Faure Pascal matrices). By the Koksma-Hlawka inequality, integration error is bounded by total variation V_HK(f) times star discrepancy D_N*, yielding nearly O(1/N) convergence—up to 100× fewer samples than IID. Randomized QMC adds a digital shift so unbiased confidence intervals can still be computed.",
      },
      {
        name: "7. Adaptive Sampling & Inverse-Transform / Box-Muller Generation",
        latex: "Z_1 = \\sqrt{-2\\ln U_1}\\cos(2\\pi U_2), \\qquad Z_2 = \\sqrt{-2\\ln U_1}\\sin(2\\pi U_2)",
        detail:
          "Adaptive sampling concentrates new draws in high-variance subregions dynamically. Every uniform draw U ∈ (0, 1) is mapped into target distributions via exact inverse-CDF transforms (Exponential, Triangular, Uniform), Box-Muller polar transforms (Normal), or Marsaglia-Tsang rejection sampling (Gamma/Beta).",
      },
      {
        name: "8. Expression AST, Topological DAG & Adaptive Binning",
        detail:
          "Formulas are parsed into an Abstract Syntax Tree (AST) and ordered via Kahn's topological sort so dependent expressions evaluate after their inputs. Histograms apply Freedman-Diaconis bin widths h = 2·IQR·N^{-1/3} for continuous outputs and exact discrete binning for binary/discrete indicators.",
      },
    ],
    interpretation: [
      "Convergence Plot: Watch the running mean and its 95% confidence envelope. Once the line stabilizes and the envelope narrows to your required precision, N is sufficient.",
      "Empirical CDF: Read any probability directly—if the curve passes through (x = 100, y = 70%), then 70% of simulated futures ended at or below 100.",
      "Percentiles: P50 is the median (half of outcomes fall below it). When Mean differs noticeably from Median, the output distribution is skewed.",
    ],
  },

  distributions: {
    title: "Distribution Explorer — Probability Theory Reference",
    subtitle: "Exact probability density, cumulative probability, and statistical moments",
    overview: [
      "A probability distribution mathematically specifies how probability mass or density is allocated across possible values of a random variable. Continuous distributions assign probability to intervals via integration of a density function f(x), whereas discrete distributions assign exact probabilities P(X = k) to countable outcomes.",
      "Understanding how parameters alter location, scale, and shape is essential for selecting realistic input assumptions before running any Monte Carlo simulation.",
    ],
    flow: [
      { title: "1. Distribution Law", detail: "Select continuous or discrete family", accent: "primary" },
      { title: "2. Parameterization", detail: "Location, scale & shape θ", accent: "accent" },
      { title: "3. Exact Evaluation", detail: "Closed-form PDF f(x) & CDF F(x)", accent: "secondary" },
      { title: "4. Analytical Moments", detail: "E[X], Var(X) & support bounds", accent: "primary" },
    ],
    equations: [
      {
        label: "Relationship Between PDF and CDF",
        latex: "F(x) = \\mathbb{P}(X \\le x) = \\int_{-\\infty}^{x} f(t)\\,dt, \\qquad f(x) = \\frac{dF(x)}{dx}",
        explanation:
          "The total area under f(x) across its entire domain equals 1. The CDF F(x) accumulates that area from left to right and is always non-decreasing from 0 to 1.",
      },
      {
        label: "Gaussian (Normal) Density",
        latex: "f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} \\exp\\!\\left(-\\frac{(x - \\mu)^2}{2\\sigma^2}\\right)",
        explanation:
          "Mean μ sets the axis of symmetry; standard deviation σ controls dispersion. Approximately 68% of mass lies within μ ± σ and 95% within μ ± 1.96σ.",
      },
      {
        label: "Log-Normal Density (Strictly Positive Quantities)",
        latex: "f(x) = \\frac{1}{x\\sigma\\sqrt{2\\pi}} \\exp\\!\\left(-\\frac{(\\ln x - \\mu)^2}{2\\sigma^2}\\right), \\quad x > 0",
        explanation:
          "If ln(X) is Normal, then X is Log-Normal. Widely used for asset prices and multiplicative growth because X cannot become negative.",
      },
    ],
    mechanisms: [
      {
        name: "Special Function Evaluation",
        detail:
          "Non-elementary distributions (Gamma, Beta, Student-t, Chi-Square) require the Lanczos Gamma approximation, regularized incomplete gamma series, and continued-fraction incomplete beta functions to evaluate exact CDFs without numerical integration.",
      },
      {
        name: "Choosing the Right Distribution",
        detail:
          "Use Normal for symmetric additive errors; Log-Normal for positive multiplicative prices; Triangular or PERT when you only know minimum, most likely, and maximum estimates; Student-t when extreme outliers occur more often than a Gaussian predicts; Poisson for rare event counts per unit time.",
      },
    ],
    interpretation: [
      "The peak of the PDF identifies the mode (single most likely value). In skewed distributions like Log-Normal or Exponential, Mode < Median < Mean.",
      "Steeper sections of the CDF correspond to higher peaks in the PDF; flat sections of the CDF indicate regions where outcomes rarely occur.",
    ],
  },

  lab: {
    title: "Probability Lab — Foundational Limit Theorems",
    subtitle: "Empirical verification of LLN, CLT, Brownian scaling, and Bayesian conditioning",
    overview: [
      "Probability theory rests on several counterintuitive limit theorems that govern how randomness behaves in aggregate. This laboratory simulates up to 200,000 independent trials so you can observe exact asymptotic laws emerging directly from raw random numbers.",
    ],
    flow: [
      { title: "1. Uniform Draws", detail: "Vectorized Float32Array PRNG", accent: "primary" },
      { title: "2. Experiment Kernel", detail: "LLN / CLT / Walk / Monty Hall", accent: "accent" },
      { title: "3. Aggregation", detail: "Running means, histograms, rates", accent: "secondary" },
      { title: "4. Theory Check", detail: "Compare against exact limits", accent: "primary" },
    ],
    equations: [
      {
        label: "Strong Law of Large Numbers (LLN)",
        latex: "\\mathbb{P}\\!\\left(\\lim_{n \\to \\infty} \\frac{1}{n}\\sum_{i=1}^{n} X_i = \\mu\\right) = 1",
        explanation:
          "Individual Bernoulli coin flips jump between 0 and 1, yet their cumulative average converges almost surely to 0.50 with fluctuations shrinking like 1 / √n.",
      },
      {
        label: "Central Limit Theorem (CLT)",
        latex: "\\frac{\\bar{X}_n - \\mu}{\\sigma / \\sqrt{n}} \\xrightarrow{d} \\mathcal{N}(0, 1)",
        explanation:
          "The average of n independent Uniform(0, 1) variables—despite starting completely flat—rapidly converges to a Gaussian bell curve with mean 0.5 and standard deviation 1 / √(12n).",
      },
      {
        label: "Symmetric 1D Random Walk & Diffusive Scaling",
        latex: "S_t = \\sum_{k=1}^{t} \\varepsilon_k, \\quad \\varepsilon_k \\in \\{-1, +1\\}, \\qquad \\text{Var}(S_t) = t \\implies \\text{SD}(S_t) = \\sqrt{t}",
        explanation:
          "Although the expected position E[S_t] remains 0, the typical distance from the origin grows proportional to √t—the discrete foundation of Brownian motion.",
      },
      {
        label: "Monty Hall Conditional Probability",
        latex: "\\mathbb{P}(\\text{Win} \\mid \\text{Stay}) = \\frac{1}{3}, \\qquad \\mathbb{P}(\\text{Win} \\mid \\text{Switch}) = \\frac{2}{3}",
        explanation:
          "Because the host knowingly eliminates a losing door from the two unchosen doors, all 2/3 probability mass originally spread across those two doors concentrates onto the single remaining unopened door.",
      },
    ],
    mechanisms: [
      {
        name: "Automatic Compute Dispatch",
        detail:
          "For small and medium trial counts, a synchronous typed-array Mulberry32 generator executes directly on the CPU with sub-millisecond latency. For large workloads when hardware WebGPU is available, the engine can dispatch parallel batches to avoid main-thread overhead.",
      },
      {
        name: "Increasing Sample Size n in CLT",
        detail:
          "At n = 1, the histogram is flat (Uniform). At n = 2, summing two uniforms forms an exact tent/triangle distribution. By n = 12, the bell curve is already nearly indistinguishable from an exact Normal distribution.",
      },
    ],
    interpretation: [
      "In the Monty Hall chart, compare the foreground simulated win-rate bars against the translucent theoretical reference bars at 33.33% and 66.67%—larger trial counts collapse the sampling gap.",
      "In Random Walk, notice that trajectories frequently remain above or below zero for long stretches (a consequence of the arcsine law) rather than crossing zero evenly.",
    ],
  },

  risk: {
    title: "Risk Analysis — Extreme Tail Quantification",
    subtitle: "Measuring downside exposure with VaR, Expected Shortfall (CVaR), and exceedance",
    overview: [
      "Standard deviation treats upside gains and downside losses symmetrically. In finance, engineering reliability, and insurance, decision makers care specifically about severe adverse outcomes in the lower tail of the distribution.",
      "Risk Analysis operates directly on the empirical sample generated by your active simulation, sorting all outcomes from worst to best to compute quantile-based and tail-expectation risk measures.",
    ],
    flow: [
      { title: "1. Empirical Sample", detail: "N simulated outcomes Y_1..Y_N", accent: "primary" },
      { title: "2. Order Statistics", detail: "Sort Y_(1) ≤ Y_(2) ≤ ... ≤ Y_(N)", accent: "accent" },
      { title: "3. Tail Thresholds", detail: "Locate (1 − α) quantile", accent: "secondary" },
      { title: "4. Tail Average", detail: "Compute CVaR & exceedance", accent: "primary" },
    ],
    equations: [
      {
        label: "Value at Risk (VaR at confidence α)",
        latex: "\\text{VaR}_{\\alpha}(Y) = \\inf\\{y \\in \\mathbb{R} : \\mathbb{P}(Y \\le y) \\ge 1 - \\alpha\\}",
        explanation:
          "At α = 95%, VaR is the 5th percentile: 95% of simulated outcomes are better than this threshold and 5% fall below it.",
      },
      {
        label: "Conditional Value at Risk (CVaR / Expected Shortfall)",
        latex: "\\text{CVaR}_{\\alpha}(Y) = \\mathbb{E}\\!\\left[Y \\mid Y \\le \\text{VaR}_{\\alpha}(Y)\\right]",
        explanation:
          "The average of all outcomes worse than VaR. Unlike VaR, CVaR is a 'coherent' risk measure—it obeys subadditivity (diversification never increases CVaR) and captures the severity of tail catastrophes.",
      },
      {
        label: "Exceedance Probability",
        latex: "\\bar{F}(x) = \\mathbb{P}(Y > x) = 1 - F(x)",
        explanation:
          "Gives the probability that the outcome exceeds any threshold x, useful for setting safety margins or target return probabilities.",
      },
    ],
    mechanisms: [
      {
        name: "Why CVaR Satisfies Artzner's Coherent Risk Axioms",
        latex: "\\rho(X + Y) \\le \\rho(X) + \\rho(Y) \\quad \\text{(Subadditivity)}",
        detail:
          "A mathematically coherent risk measure must satisfy monotonicity, translation invariance, positive homogeneity, and subadditivity (merging two portfolios cannot create more risk than the sum of their individual risks). VaR can violate subadditivity on skewed or jump-prone assets; CVaR always satisfies all four axioms and is convex, making it directly optimizable.",
      },
      {
        name: "Non-Parametric Empirical Tail Estimation",
        detail:
          "Rather than assuming Gaussian tails (which assign near-zero probability to 5-sigma market crashes), Quanteon evaluates VaR and CVaR directly from sorted empirical order statistics, faithfully capturing skewness, jumps, and fat tails.",
      },
      {
        name: "Tail Sample Size Requirement",
        detail:
          "At α = 99%, only 1% of draws fall in the tail. Running N ≥ 10,000 iterations ensures at least 100 tail realizations contribute to the CVaR average, keeping estimation variance low.",
      },
    ],
    interpretation: [
      "A wide separation between VaR and CVaR indicates a heavy left tail: when bad scenarios happen, they tend to be much worse than the VaR cutoff.",
      "Use the Exceedance Curve to answer concrete probability questions such as 'What is the probability that profit exceeds zero?' or 'What is the chance a project finishes under budget?'",
    ],
  },

  sensitivity: {
    title: "Sensitivity Analysis — Attribution & Perturbation",
    subtitle: "Common Random Numbers OAT shocks, rank correlations, and variance decomposition",
    overview: [
      "Complex models often depend on many uncertain variables, yet typically two or three inputs account for over 80% of the total uncertainty in the output. Sensitivity Analysis quantifies both how strongly each input shifts the expected output and what share of total output variance it explains.",
    ],
    flow: [
      { title: "1. Shared CRN Draws", detail: "N joint realizations of all inputs", accent: "primary" },
      { title: "2. OAT Perturbation", detail: "Shift X_j by −δ and +δ", accent: "accent" },
      { title: "3. Joint Correlation", detail: "Compute Pearson r & Spearman ρ", accent: "secondary" },
      { title: "4. Variance Share", detail: "Normalize r_j² / Σ r_k²", accent: "primary" },
    ],
    equations: [
      {
        label: "Common Random Numbers (CRN) OAT Output Delta",
        latex: "\\Delta_j^{\\pm} = \\frac{1}{N}\\sum_{i=1}^{N} \\left[f\\!\\left(X^{(i)} \\pm \\delta_j e_j\\right) - f\\!\\left(X^{(i)}\\right)\\right]",
        explanation:
          "Reuses the exact same random draws X^(i) while shifting only input j by ±δ_j. Canceling shared random noise yields accurate expected output deltas even for discontinuous step() or max() models.",
      },
      {
        label: "Pearson Linear Correlation & Spearman Rank Correlation",
        latex: "r_{X,Y} = \\frac{\\text{Cov}(X, Y)}{\\sigma_X \\sigma_Y}, \\qquad \\rho_{X,Y} = r_{\\text{rank}(X),\\,\\text{rank}(Y)}",
        explanation:
          "Pearson r measures linear strength in [−1, +1]. Spearman ρ computes Pearson correlation on the ranked data, detecting curved monotonic relationships that linear correlation understates.",
      },
      {
        label: "Normalized Variance Share",
        latex: "V_j = \\frac{r_j^2}{\\sum_{k=1}^{m} r_k^2} \\times 100\\%",
        explanation:
          "For independent inputs in approximately additive models, r_j² equals the fraction of output variance explained by variable j.",
      },
    ],
    mechanisms: [
      {
        name: "One-At-A-Time (OAT) Shock Bandwidth",
        detail:
          "Each input's perturbation δ_j equals its analytical mean multiplied by the chosen perturbation fraction (e.g. ±20%), or its standard deviation times that fraction when the mean is zero. Sweeping the bandwidth tests whether sensitivity is linear or accelerates under larger shocks.",
      },
      {
        name: "Positive vs. Inverse Sensitivity",
        detail:
          "If increasing an input lowers the expected output (for example, larger x or y coordinates in Estimating π push more points outside the unit circle), its correlation is negative and its Low shock produces a positive Δ while its High shock produces a negative Δ.",
      },
    ],
    interpretation: [
      "Tornado Chart: Variables are ranked from largest total output swing at the top to smallest at the bottom. Concentrate data collection and risk mitigation on the top rows.",
      "Compare Pearson r with Spearman ρ: if they closely agree, the model behaves nearly linearly with respect to that input; if |ρ| > |r|, nonlinearity or thresholds are present.",
    ],
  },

  history: {
    title: "Experiment History — Reproducible Archiving",
    subtitle: "Comparing parameter regimes and tracking statistical convergence across runs",
    overview: [
      "Scientific modeling relies on controlled comparison: changing a single assumption while holding the random seed and all other parameters fixed, then measuring the resulting shift in distribution moments.",
      "Saved snapshots preserve the complete model specification (variables, constants, LaTeX formulas) together with the executed statistics so past results can be audited or reproduced at any time.",
    ],
    flow: [
      { title: "1. Capture State", detail: "Model spec + summary stats", accent: "primary" },
      { title: "2. Local Archive", detail: "Persistent browser storage", accent: "accent" },
      { title: "3. Cross-Run Diff", detail: "Compare μ, σ & quantiles", accent: "secondary" },
      { title: "4. Reproduce", detail: "Reload exact seed & config", accent: "primary" },
    ],
    equations: [
      {
        label: "Relative Effect Size Between Two Runs",
        latex: "\\Delta_{\\%} = \\frac{\\hat{\\mu}_B - \\hat{\\mu}_A}{|\\hat{\\mu}_A|} \\times 100\\%, \\qquad d = \\frac{\\hat{\\mu}_B - \\hat{\\mu}_A}{\\sqrt{(s_A^2 + s_B^2)/2}}",
        explanation:
          "Compares both the percentage change in mean and the standardized difference (Cohen's d) relative to the pooled simulation spread.",
      },
    ],
    mechanisms: [
      {
        name: "Controlled Experimentation Protocol",
        detail:
          "To measure the pure effect of a formula or parameter change without Monte Carlo sampling noise, keep the PRNG seed identical between Run A and Run B, save both snapshots, and compare their means and tail quantiles side by side.",
      },
    ],
    interpretation: [
      "If the difference between two runs' means is smaller than twice their combined standard error (SE = s / √N), the observed gap may simply be random sampling noise—increase N to verify.",
    ],
  },

  settings: {
    title: "Settings — Engine Defaults & Environment",
    subtitle: "Configuring baseline statistical precision and workspace behavior",
    overview: [
      "Default simulation settings govern the trade-off between computational speed and statistical precision across all studio runs.",
    ],
    flow: [
      { title: "1. Precision Target", detail: "Iterations N & confidence α", accent: "primary" },
      { title: "2. Sampling Default", detail: "IID vs QMC / LHS", accent: "accent" },
      { title: "3. Persistence", detail: "Stored locally on device", accent: "secondary" },
    ],
    equations: [
      {
        label: "Required Sample Size for Target Margin of Error E",
        latex: "N \\ge \\left(\\frac{z_{\\alpha/2}\\,\\sigma}{E}\\right)^2",
        explanation:
          "Determines how many iterations N are needed so that the half-width of the confidence interval around the mean is at most E.",
      },
    ],
    mechanisms: [
      {
        name: "Confidence Level α & Critical Value z",
        detail:
          "Raising α from 95% (z = 1.96) to 99% (z = 2.576) widens confidence intervals by 31% to guarantee stronger coverage of the true expected value.",
      },
    ],
    interpretation: [
      "For rapid exploratory modeling, N = 5,000–10,000 iterations provides fast feedback; for publication-grade tail risk (99% VaR/CVaR), increase N to 25,000–50,000.",
    ],
  },

  portfolio: {
    title: "Portfolio — Quantitative Asset Allocation",
    subtitle: "Markowitz Mean-Variance, Risk Parity (ERC), and Efficient Frontier optimization",
    overview: [
      "Portfolio optimization determines the capital weights w_1, ..., w_n across multiple assets to achieve the highest expected return for a chosen risk budget, or the lowest possible volatility. Because asset returns are imperfectly correlated, combining assets cancels part of their individual fluctuations.",
      "Quanteon solves these constrained quadratic and convex optimization problems numerically in pure TypeScript and traces the complete Efficient Frontier.",
    ],
    flow: [
      { title: "1. Return & Risk Inputs", detail: "Expected μ & covariance Σ", accent: "primary" },
      { title: "2. Convex Solver", detail: "MVO, MinVar, Max Sharpe, ERC", accent: "accent" },
      { title: "3. Constraints", detail: "Σ w_i = 1, w_i ≥ 0", accent: "secondary" },
      { title: "4. Frontier & Attribution", detail: "Optimal curve & risk share", accent: "primary" },
    ],
    equations: [
      {
        label: "Portfolio Return & Variance",
        latex: "\\mu_p = \\mathbf{w}^\\top \\boldsymbol{\\mu}, \\qquad \\sigma_p^2 = \\mathbf{w}^\\top \\boldsymbol{\\Sigma} \\mathbf{w} = \\sum_{i,j} w_i w_j \\Sigma_{ij}",
        explanation:
          "Cross-terms w_i w_j Σ_ij show why low or negative correlation between assets shrinks total portfolio variance below the weighted average of individual variances.",
      },
      {
        label: "Sharpe Ratio & Equal Risk Contribution (Risk Parity)",
        latex: "\\text{SR} = \\frac{\\mu_p - r_f}{\\sigma_p}, \\qquad \\text{RC}_i = w_i \\frac{(\\boldsymbol{\\Sigma}\\mathbf{w})_i}{\\sigma_p} = \\frac{\\sigma_p}{n}",
        explanation:
          "Maximum Sharpe finds the tangency portfolio with the steepest return-per-unit-risk slope. Risk Parity equalizes each asset's marginal risk contribution RC_i so no single volatile asset dominates portfolio risk.",
      },
    ],
    mechanisms: [
      {
        name: "Markowitz Lagrangian & KKT Optimality",
        latex: "\\mathcal{L}(\\mathbf{w}, \\lambda_1, \\lambda_2) = \\frac{1}{2}\\mathbf{w}^\\top\\boldsymbol{\\Sigma}\\mathbf{w} - \\lambda_1(\\mathbf{w}^\\top\\boldsymbol{\\mu} - \\mu^*) - \\lambda_2(\\mathbf{w}^\\top\\mathbf{1} - 1)",
        detail:
          "At an optimal portfolio, the marginal variance contribution of every active asset is a linear combination of its expected return and the budget constraint. Long-only bounds (w_i ≥ 0) are enforced via Karush-Kuhn-Tucker (KKT) active-set / projected gradient conditions.",
      },
      {
        name: "Euler Homogeneous Risk Decomposition (Risk Parity)",
        latex: "\\sigma_p(\\mathbf{w}) = \\sum_{i=1}^{n} w_i \\frac{\\partial \\sigma_p}{\\partial w_i} = \\sum_{i=1}^{n} \\text{RC}_i",
        detail:
          "Because portfolio volatility σ_p(w) is positively homogeneous of degree 1, Euler's theorem guarantees it decomposes additively into exact per-asset risk contributions RC_i. Equal Risk Contribution solves RC_1 = RC_2 = ... = RC_n so volatile assets cannot silently dominate portfolio drawdowns.",
      },
    ],
    interpretation: [
      "Any portfolio lying strictly below the Efficient Frontier is dominated—another weight combination exists with either higher return for the same risk or lower risk for the same return.",
      "Check the Diversification Ratio (weighted average asset volatility divided by portfolio volatility): values significantly above 1.0 confirm genuine diversification benefit.",
    ],
  },

  backtest: {
    title: "Backtesting — Event-Driven Strategy & Execution",
    subtitle: "Historical replay, order matching, transaction costs, and Almgren-Chriss liquidation",
    overview: [
      "A trading strategy that appears profitable in theory can lose money once realistic market microstructure is accounted for: commissions, bid-ask spreads, partial fills, and price impact when large orders move the market.",
      "The backtesting engine replays market events in strict chronological order using a binary min-heap event queue, preventing look-ahead bias while tracking realized PnL, cash, positions, and drawdowns.",
    ],
    flow: [
      { title: "1. Event Queue", detail: "Chronological bar & order heap", accent: "primary" },
      { title: "2. Strategy Logic", detail: "Signal generation on past data", accent: "accent" },
      { title: "3. Execution & Slippage", detail: "OrderBook & impact cost model", accent: "secondary" },
      { title: "4. Performance Audit", detail: "Equity, Sharpe & Max Drawdown", accent: "primary" },
    ],
    equations: [
      {
        label: "Maximum Drawdown (Peak-to-Trough Decline)",
        latex: "\\text{MDD} = \\max_{t} \\left(\\frac{\\max_{s \\le t} E_s - E_t}{\\max_{s \\le t} E_s}\\right)",
        explanation:
          "Captures the largest percentage loss experienced from an equity high-water mark to a subsequent trough.",
      },
      {
        label: "Almgren-Chriss Optimal Liquidation Objective",
        latex: "\\min_{\\{n_k\\}} \\Big(\\mathbb{E}[\\text{Cost}] + \\lambda \\cdot \\text{Var}[\\text{Cost}]\\Big), \\qquad \\sum_{k=1}^{K} n_k = Q",
        explanation:
          "Balances two competing forces when liquidating Q shares: trading too fast incurs steep temporary market impact (slippage), while trading too slowly exposes remaining inventory to adverse price volatility. Risk aversion λ controls front-loading.",
      },
    ],
    mechanisms: [
      {
        name: "Look-Ahead Bias Prevention",
        detail:
          "Orders generated on bar t are only filled against subsequent liquidity with configured spread and impact models, ensuring the strategy never trades on future information.",
      },
      {
        name: "Almgren-Chriss Trajectory",
        detail:
          "Solves the hyperbolic sine/cosine Euler-Lagrange solution for optimal share inventory over time: when λ → 0, the schedule becomes uniform (TWAP); as λ increases, sales become increasingly front-loaded.",
      },
    ],
    interpretation: [
      "Compare gross return against net return after fees and slippage: strategies with high turnover can appear strong gross yet turn negative once realistic execution costs are applied.",
      "Inspect the drawdown curve alongside the equity curve to assess how long recovery periods last.",
    ],
  },

  data: {
    title: "Market Data — Stochastic Price Models & Features",
    subtitle: "Live OHLCV ingestion, SDE price generators, and point-in-time technical indicators",
    overview: [
      "Quantitative pipelines rely on structured OHLCV (Open, High, Low, Close, Volume) time series. Market Data supports both live daily market candles fetched from public exchange APIs and synthetic price histories generated from classic stochastic differential equations (SDEs).",
      "All price series pass through a point-in-time FeatureStore that computes rolling indicators using strictly past observations.",
    ],
    flow: [
      { title: "1. Market Feed / SDE", detail: "Live REST or GBM/Heston/Merton", accent: "primary" },
      { title: "2. Bar Normalization", detail: "Time-ordered OHLCV series", accent: "accent" },
      { title: "3. FeatureStore", detail: "Rolling VWAP, RSI & Realized Vol", accent: "secondary" },
      { title: "4. Signal Inspection", detail: "Price, Volume & Momentum", accent: "primary" },
    ],
    equations: [
      {
        label: "Geometric Brownian Motion (GBM) & Merton Jump-Diffusion",
        latex: "\\frac{dS_t}{S_t} = \\mu\\,dt + \\sigma\\,dW_t + (J - 1)\\,dN_t",
        explanation:
          "Drift μ drives long-term trend, diffusion σ dW_t adds continuous Gaussian noise, and the Poisson jump term dN_t (intensity λ) injects sudden discontinuous shocks observed in real crashes.",
      },
      {
        label: "Heston Stochastic Volatility",
        latex: "dv_t = \\kappa(\\theta - v_t)\\,dt + \\xi\\sqrt{v_t}\\,dW_t^{(v)}, \\qquad \\text{Corr}(dW_t^{(S)}, dW_t^{(v)}) = \\rho",
        explanation:
          "Allows variance v_t to fluctuate randomly while mean-reverting toward θ at speed κ. Negative correlation ρ produces the leverage effect where falling prices trigger spikes in volatility.",
      },
      {
        label: "14-Period RSI & Annualized Realized Volatility",
        latex: "\\text{RSI} = 100 - \\frac{100}{1 + \\text{RS}}, \\qquad \\hat{\\sigma}_{\\text{ann}} = \\sqrt{252 \\cdot \\frac{1}{n-1}\\sum_{t=1}^{n} (r_t - \\bar{r})^2}",
        explanation:
          "RSI normalizes the ratio of average 14-day gains to losses onto [0, 100]. Realized volatility scales daily log-return standard deviation by √252 trading days per year.",
      },
    ],
    mechanisms: [
      {
        name: "Live Exchange Feeds vs. Synthetic SDEs",
        detail:
          "Live providers (such as Binance and Coinbase) fetch real daily candles directly into the FeatureStore. Synthetic mode lets you isolate specific mathematical regimes—constant volatility (GBM), volatility clustering (Heston), or tail crashes (Merton)—to stress-test algorithms.",
      },
      {
        name: "Point-in-Time Feature Integrity",
        detail:
          "Rolling VWAP(14), RSI(14), and Realized Volatility(14) are computed strictly over trailing windows [t − 13, t] so no future price leaks into historical features.",
      },
    ],
    interpretation: [
      "When Close price trades persistently above VWAP(14) on rising volume, buyers are absorbing supply above the volume-weighted benchmark.",
      "RSI above 70 flags stretched upward momentum; RSI below 30 flags stretched downward momentum.",
    ],
  },

  research: {
    title: "Research Lab — Frontier Quantitative Algorithms",
    subtitle: "Rough volatility, path signatures, neural operators, QUBO annealing, and causal inference",
    overview: [
      "Modern quantitative research extends far beyond classical Brownian motion and linear regression. This laboratory implements five active research methodologies directly in TypeScript so you can vary their mathematical hyperparameters and inspect their behavior.",
    ],
    flow: [
      { title: "1. Mathematical Model", detail: "Rough Vol / Sig / FNO / QUBO / Causal", accent: "primary" },
      { title: "2. Discretization", detail: "Markovian lift / Spectral / Annealing", accent: "accent" },
      { title: "3. Solver Execution", detail: "Deterministic seeded computation", accent: "secondary" },
      { title: "4. Structural Output", detail: "Trajectories, energy & DAG effects", accent: "primary" },
    ],
    equations: [
      {
        label: "Rough Bergomi Fractional Volatility (H < 0.5)",
        latex: "v_t = v_0 \\exp\\!\\left(\\eta \\int_0^t (t - s)^{H - 1/2} dW_s - \\frac{1}{2}\\eta^2 t^{2H}\\right)",
        explanation:
          "Approximated via a Spectral Markovian multi-factor lift of the singular power-law kernel (t − s)^{H − 1/2}. Smaller Hurst exponents H produce jagged, realistic volatility clusters.",
      },
      {
        label: "Truncated Path Signature & Signature MMD",
        latex: "S(X)_{0,T}^{(k)} = \\int_{0 < t_1 < \\dots < t_k < T} dX_{t_1} \\otimes \\dots \\otimes dX_{t_k}",
        explanation:
          "Iterated integrals uniquely summarize the geometric shape and ordering of a time series, enabling Maximum Mean Discrepancy (MMD) distance tests between two stochastic regimes.",
      },
      {
        label: "QUBO Energy & Double Machine Learning (DML)",
        latex: "E(\\mathbf{x}) = \\mathbf{x}^\\top Q \\mathbf{x}, \\qquad \\hat{\\theta}_{\\text{DML}} = \\frac{\\sum \\tilde{T}_i \\tilde{Y}_i}{\\sum \\tilde{T}_i^2}",
        explanation:
          "Simulated Quantum Annealing searches binary vectors x ∈ {0,1}^n to minimize combinatorial energy E(x). DML orthogonalizes treatment T and outcome Y against confounders to isolate unbiased causal effects.",
      },
    ],
    mechanisms: [
      {
        name: "Fourier Neural Operator (FNO) & Martingale Neural SDE",
        detail:
          "FNO learns PDE solution operators directly in frequency space via Fast Fourier Transforms, while Martingale Neural SDEs enforce risk-neutral no-arbitrage drift constraints during path generation.",
      },
      {
        name: "Adaptive Stress Hurst Exponent",
        detail:
          "Allows the roughness parameter H(v_t) to decrease dynamically when instantaneous variance rises, reproducing the empirical roughening of volatility during market stress.",
      },
    ],
    interpretation: [
      "In QUBO Annealing, a monotonically declining energy curve confirms that the annealing schedule is escaping local minima toward the global optimum.",
      "In Causal Discovery, directed edges indicate estimated cause-and-effect direction rather than mere symmetric correlation.",
    ],
  },

  compute: {
    title: "GPU & Compute — Parallel Path Generation & Profiling",
    subtitle: "High-throughput stochastic path kernels, workgroup dispatch, and lognormal convergence",
    overview: [
      "Monte Carlo simulation is 'embarrassingly parallel': every simulated path evolves independently of every other path. Mapping each path to its own parallel thread allows tens of thousands of multi-step trajectories to be evaluated in milliseconds.",
      "This benchmark executes @quanteon/gpu's path-generation kernel across N paths × T time steps, computes summary moments via reduction, and profiles end-to-end throughput.",
    ],
    flow: [
      { title: "1. Grid Planning", detail: "Workgroups = ceil(N / 64)", accent: "primary" },
      { title: "2. Parallel RNG", detail: "Independent Gaussian Z_{i,t}", accent: "accent" },
      { title: "3. SDE Stepping", detail: "Evolve S_0 → S_T over T steps", accent: "secondary" },
      { title: "4. Reduction", detail: "Mean, StdDev & terminal histogram", accent: "primary" },
    ],
    equations: [
      {
        label: "Exact Discrete GBM Path Step",
        latex: "S_{t+\\Delta t} = S_t \\exp\\!\\left(\\left(\\mu - \\frac{1}{2}\\sigma^2\\right)\\Delta t + \\sigma\\sqrt{\\Delta t}\\,Z\\right), \\quad Z \\sim \\mathcal{N}(0, 1)",
        explanation:
          "Each path begins at S_0 = 100 and advances T = nSteps / 252 years. Notice the −½σ² Itô correction term: without it, the exponential of a random walk would drift upward artificially.",
      },
      {
        label: "Theoretical Terminal Expectation & Throughput",
        latex: "\\mathbb{E}[S_T] = S_0 e^{\\mu T}, \\qquad \\text{Throughput} = \\frac{N_{\\text{paths}}}{t_{\\text{elapsed}}}",
        explanation:
          "With S_0 = 100, μ = 6%, and 50 trading days (T ≈ 0.198 yr), the theoretical terminal mean is 100 · e^{0.06 × 0.198} ≈ 101.20 regardless of volatility σ.",
      },
    ],
    mechanisms: [
      {
        name: "Workgroup Dispatch & Automatic Fallback",
        detail:
          "The dispatch planner partitions N paths into fixed-size thread workgroups (64 threads per group). When compiled WGSL compute shaders are available on hardware WebGPU, execution runs on the GPU; otherwise it executes seamlessly on a vectorized Float32Array CPU kernel using Mulberry32 and Box-Muller transforms.",
      },
      {
        name: "Scaling Behavior",
        detail:
          "Total floating-point work scales linearly as O(N × T). Doubling either the number of paths or the number of time steps approximately doubles compute time while leaving per-step throughput steady.",
      },
    ],
    interpretation: [
      "Terminal Value Distribution: Should display a smooth, slightly right-skewed Log-Normal bell curve centered near 101.2. Raising volatility σ widens the distribution and accentuates the right tail without changing the theoretical mean.",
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
                {step.detail}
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
        <section className="flex flex-col gap-2">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
            <Sparkles className="h-3.5 w-3.5" />
            Mathematical Purpose
          </div>
          {guide.overview.map((para, i) => (
            <p key={i} className="text-[var(--q-text)]/90 text-xs sm:text-[13px]">
              {para}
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
              <p className="text-[12px] text-[var(--q-text-muted)]">
                {eq.explanation}
              </p>
            </div>
          ))}
        </section>

        {/* Under-the-Hood Algorithms & Methodology */}
        <section className="flex flex-col gap-2.5">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-secondary)]">
            <Cpu className="h-3.5 w-3.5" />
            Algorithms & Computational Mechanics
          </div>
          <div className="grid grid-cols-1 gap-2.5">
            {guide.mechanisms.map((mech, idx) => (
              <motion.div
                key={mech.name}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: Math.min(idx * 0.04, 0.25), duration: 0.2 }}
                className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3.5 py-2.5"
              >
                <div className="text-xs font-semibold text-[var(--q-primary)]">
                  {mech.name}
                </div>
                {mech.latex && (
                  <div className="my-2 overflow-x-auto rounded-lg border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-primary)_5%,var(--q-bg))] px-2.5 py-1.5 text-center">
                    <LatexRender latex={mech.latex} displayMode />
                  </div>
                )}
                <div className="mt-0.5 text-[12px] text-[var(--q-text-muted)]">
                  {mech.detail}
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
          <ul className="list-disc pl-5 space-y-1.5 text-[12px] text-[var(--q-text-muted)]">
            {guide.interpretation.map((tip, i) => (
              <li key={i}>{tip}</li>
            ))}
          </ul>
        </section>
      </div>
    </FloatingModal>
  );
};
