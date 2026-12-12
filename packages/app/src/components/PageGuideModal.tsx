import React from "react";
import {
  ArrowRight,
  BookOpen,
  ExternalLink,
  GitBranch,
  Sigma,
  Sliders,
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

interface ControlGuide {
  name: string;
  detail: string;
}

interface PageGuideSpec {
  title: string;
  subtitle: string;
  overview: string[];
  flow: FlowStep[];
  equations: EquationBlock[];
  controls: ControlGuide[];
  readingResults: string[];
}

const PAGE_GUIDES: Record<string, PageGuideSpec> = {
  overview: {
    title: "Overview — Executive Workspace Guide",
    subtitle: "How the Quanteon quantitative modeling environment connects every engine",
    overview: [
      "The Overview page serves as the central command center of Quanteon. It summarizes the currently active stochastic (random) model, displays headline statistical measurements from the most recent simulation run, and provides direct navigation into every analytical module.",
      "In quantitative modeling, an outcome such as a project completion time, an investment return, or a physical measurement is rarely a single fixed number. Instead, it depends on uncertain inputs. Quanteon represents each uncertain input as a probability distribution and evaluates thousands of possible futures simultaneously.",
    ],
    flow: [
      { title: "1. Define Model", detail: "Random inputs & formulas", accent: "primary" },
      { title: "2. Sample Futures", detail: "PRNG / Quasi-MC engine", accent: "accent" },
      { title: "3. Compute Stats", detail: "Mean, VaR, percentiles", accent: "secondary" },
      { title: "4. Inspect & Act", detail: "Charts, risk & optimization", accent: "primary" },
    ],
    equations: [
      {
        label: "Sample Mean (Expected Value)",
        latex: "\\bar{Y} = \\frac{1}{N} \\sum_{i=1}^{N} Y_i",
        explanation:
          "The arithmetic average across all N simulated outcomes Y_1, Y_2, ..., Y_N. As N grows larger, the sample mean converges to the true mathematical expectation E[Y].",
      },
      {
        label: "Sample Standard Deviation (Spread)",
        latex: "s = \\sqrt{\\frac{1}{N - 1} \\sum_{i=1}^{N} (Y_i - \\bar{Y})^2}",
        explanation:
          "Measures how widely individual simulated outcomes scatter around the average. A larger s indicates higher uncertainty or risk.",
      },
    ],
    controls: [
      {
        name: "Top Bar Simulate Button",
        detail:
          "Executes the currently loaded model across all configured iterations. The neon progress bar along the bottom edge of the top bar tracks real-time completion.",
      },
      {
        name: "Command Palette (⌘K / Jump to engine)",
        detail:
          "Opens a searchable glass modal to jump instantly to any of the 14 workspace pages without using the sidebar.",
      },
      {
        name: "Theme Switcher",
        detail:
          "Switches the interface between dark neon glassmorphic palettes and light arctic glass while preserving contrast and chart readability.",
      },
    ],
    readingResults: [
      "Check the Sample Mean first to see the central expected outcome, then inspect the Standard Deviation and P5–P95 interval to gauge how wide the range of plausible futures is.",
      "If no simulation has been executed yet, click Simulate in the top bar to populate live metrics across Overview, Risk Analysis, and Sensitivity.",
    ],
  },

  studio: {
    title: "Simulation Studio — Complete Guide",
    subtitle: "Monte Carlo simulation, custom LaTeX equation modeling, and convergence diagnostics",
    overview: [
      "The Simulation Studio is the core laboratory for Monte Carlo simulation. A Monte Carlo simulation solves complex problems involving uncertainty by generating thousands of random scenarios, computing your mathematical formula for each scenario, and studying the resulting distribution of outcomes.",
      "You may select a built-in preset (such as Estimating π, Black-Scholes Option Pricing, or Project Timeline) or click New Model to design your own custom stochastic model from scratch with random variables, fixed constants, and live LaTeX equations.",
    ],
    flow: [
      { title: "1. Input Variables", detail: "X ~ Distribution(θ)", accent: "primary" },
      { title: "2. Sampling Strategy", detail: "IID, LHS, Sobol, Antithetic", accent: "accent" },
      { title: "3. Expression DAG", detail: "Evaluate formulas in order", accent: "secondary" },
      { title: "4. Accumulator", detail: "Histogram, CDF, Convergence", accent: "primary" },
    ],
    equations: [
      {
        label: "Monte Carlo Expectation Estimator",
        latex: "\\hat{\\mu}_N = \\frac{1}{N} \\sum_{i=1}^{N} f\\!\\left(X^{(i)}\\right) \\xrightarrow{N \\to \\infty} \\mathbb{E}[f(X)]",
        explanation:
          "For each trial i = 1, ..., N, the engine draws a random vector X^(i) from your chosen distributions and evaluates your formula f(X^(i)). The average approaches the true expected value.",
      },
      {
        label: "Standard Error & 95% Confidence Interval",
        latex: "\\text{SE} = \\frac{s}{\\sqrt{N}}, \\qquad \\text{CI}_{95\\%} = \\hat{\\mu}_N \\pm 1.96 \\cdot \\text{SE}",
        explanation:
          "Because the error shrinks proportional to 1 / √N, quadrupling the number of iterations cuts estimation error in half. Quasi-Monte Carlo methods (Sobol, Halton) can converge even faster.",
      },
    ],
    controls: [
      {
        name: "New Model / Model & Equations",
        detail:
          "Opens the floating glass Model, Variables & LaTeX Expression Builder modal. You can add stochastic variables (choosing from 15+ probability distributions), deterministic constants, and derived formulas with clickable math tokens and live KaTeX preview.",
      },
      {
        name: "Sampling Strategy",
        detail:
          "Standard Monte Carlo draws independent random samples; Latin Hypercube (LHS) ensures even coverage of each variable; Antithetic Variates pairs U with 1 − U to cancel noise; Sobol/Halton use low-discrepancy quasi-random sequences for faster convergence.",
      },
      {
        name: "Iterations (N) & PRNG Seed",
        detail:
          "Iterations controls how many scenarios are simulated (higher N gives smoother histograms and tighter confidence bands). The PRNG Seed fixes the Xoshiro128** random number generator so identical seeds reproduce identical results.",
      },
    ],
    readingResults: [
      "Histogram: Shows how frequently each output value occurred. Discrete/binary models (such as Estimating π, where each dart scores 0 or 4) display exact discrete bars; continuous models display Freedman-Diaconis bins.",
      "Empirical CDF: Plots P(Y ≤ x), the probability that the output will be less than or equal to any threshold x.",
      "Convergence: Tracks the running average as N increases along with its 95% confidence band. A flat, narrow band confirms your simulation has converged.",
      "Percentiles: Summarizes key quantiles from Min and P5 through Median (P50) up to P95 and Max.",
    ],
  },

  distributions: {
    title: "Distribution Explorer — Complete Guide",
    subtitle: "Understanding probability density functions (PDF) and cumulative distribution functions (CDF)",
    overview: [
      "A probability distribution is a mathematical rule that describes how likely different numerical outcomes are. Continuous distributions (such as Normal, Log-Normal, Beta, Gamma, and Student-t) model measurements on a continuum, while discrete distributions (such as Binomial and Poisson) model whole-number counts.",
      "This page lets you adjust distribution parameters in real time and immediately inspect the exact analytical curves, theoretical mean, variance, skewness, and kurtosis.",
    ],
    flow: [
      { title: "1. Select Family", detail: "Continuous or discrete", accent: "primary" },
      { title: "2. Set Parameters", detail: "Location, scale, shape", accent: "accent" },
      { title: "3. Analytical Grid", detail: "Exact PDF f(x) & CDF F(x)", accent: "secondary" },
      { title: "4. Moments", detail: "Mean, variance, support", accent: "primary" },
    ],
    equations: [
      {
        label: "Probability Density & Cumulative Distribution",
        latex: "F(x) = \\mathbb{P}(X \\le x) = \\int_{-\\infty}^{x} f(t)\\,dt",
        explanation:
          "The PDF f(x) shows the relative likelihood near x (the height of the bell curve). The CDF F(x) is the total area under the PDF to the left of x, always rising smoothly from 0 to 1.",
      },
      {
        label: "Gaussian (Normal) Distribution",
        latex: "f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} \\exp\\!\\left(-\\frac{(x - \\mu)^2}{2\\sigma^2}\\right)",
        explanation:
          "μ (mu) shifts the center of the bell curve left or right; σ (sigma) controls how wide or narrow the curve is.",
      },
    ],
    controls: [
      {
        name: "Distribution Selector",
        detail:
          "Switches between continuous and discrete probability families. Each family automatically exposes its mathematically valid parameters.",
      },
      {
        name: "Parameter Sliders",
        detail:
          "Continuously adjust shape, scale, or location parameters and observe how the curve shifts, stretches, or skews in real time.",
      },
    ],
    readingResults: [
      "The PDF chart highlights where outcomes are most concentrated (the peak is the mode).",
      "The CDF chart lets you read off percentiles immediately: wherever the curve crosses 0.50 on the vertical axis is the median.",
    ],
  },

  lab: {
    title: "Probability Lab — Complete Guide",
    subtitle: "Interactive experiments demonstrating foundational theorems of probability theory",
    overview: [
      "The Probability Lab turns four cornerstone theorems of probability theory into live, interactive simulations. Rather than merely reading formulas, you can vary the number of trials and observe theoretical laws emerge directly from random draws.",
      "Computation automatically chooses between a fast synchronous typed-array CPU engine and WebGPU parallel compute depending on workload size and hardware support.",
    ],
    flow: [
      { title: "1. Choose Theorem", detail: "LLN, CLT, Walk, Monty Hall", accent: "primary" },
      { title: "2. Auto-Dispatch", detail: "Fastest CPU / WebGPU path", accent: "accent" },
      { title: "3. Simulate Trials", detail: "Up to 200,000 draws", accent: "secondary" },
      { title: "4. Compare Theory", detail: "Empirical vs exact limit", accent: "primary" },
    ],
    equations: [
      {
        label: "Law of Large Numbers (LLN)",
        latex: "\\bar{X}_n = \\frac{1}{n}\\sum_{i=1}^{n} X_i \\xrightarrow{n \\to \\infty} \\mu",
        explanation:
          "As you flip a fair coin more times, the proportion of heads converges to 0.50 even though individual flips remain unpredictable.",
      },
      {
        label: "Central Limit Theorem (CLT)",
        latex: "\\frac{\\bar{X}_n - \\mu}{\\sigma / \\sqrt{n}} \\xrightarrow{d} \\mathcal{N}(0, 1)",
        explanation:
          "Even when individual draws are flat (Uniform on [0, 1]), averaging n independent draws produces a bell-shaped Normal distribution as n increases.",
      },
      {
        label: "Monty Hall Conditional Probability",
        latex: "\\mathbb{P}(\\text{Win} \\mid \\text{Stay}) = \\frac{1}{3}, \\qquad \\mathbb{P}(\\text{Win} \\mid \\text{Switch}) = \\frac{2}{3}",
        explanation:
          "Your initial door has a 1/3 chance of hiding the car. Because the host always reveals a goat behind one of the other two doors, switching captures the remaining 2/3 probability.",
      },
    ],
    controls: [
      {
        name: "Theorem Tabs",
        detail:
          "Switch between Law of Large Numbers, Central Limit Theorem, 1D Symmetric Random Walk, and the Monty Hall Problem.",
      },
      {
        name: "Number of Trials & Sample Size (n)",
        detail:
          "Increase Trials to reduce random noise and see empirical measurements tighten onto the exact theoretical line. In CLT mode, increase n to watch the histogram morph from a flat box (n = 1) into a triangle (n = 2) and then a Gaussian bell curve.",
      },
      {
        name: "Reseed Button",
        detail:
          "Advances the random seed to generate a fresh independent realization of the experiment.",
      },
    ],
    readingResults: [
      "In Monty Hall, the wider translucent gray bars show the exact theoretical probabilities (33.33% and 66.67%), while the neon bars overlaid in front show your simulated win rates.",
      "In Random Walk, three independent trajectories wander away from zero at a typical distance proportional to √t (diffusive Brownian scaling).",
    ],
  },

  risk: {
    title: "Risk Analysis — Complete Guide",
    subtitle: "Quantifying downside risk with Value at Risk (VaR), CVaR, and tail exceedance",
    overview: [
      "Knowing the average outcome of a model is rarely enough — decision makers must know how severe the worst-case outcomes can be. Risk Analysis inspects the lower tail (worst outcomes) of your active simulation results from Simulation Studio.",
      "It computes institutional-grade tail risk metrics including Value at Risk (VaR), Conditional Value at Risk (CVaR / Expected Shortfall), and full exceedance probability curves.",
    ],
    flow: [
      { title: "1. Simulation Output", detail: "Samples from Studio", accent: "primary" },
      { title: "2. Sort Distribution", detail: "Order worst to best", accent: "accent" },
      { title: "3. Cut Tail at α", detail: "VaR & CVaR thresholds", accent: "secondary" },
      { title: "4. Exceedance", detail: "Tail probability curve", accent: "primary" },
    ],
    equations: [
      {
        label: "Value at Risk (VaR at confidence level α)",
        latex: "\\text{VaR}_{\\alpha}(Y) = Q_{1 - \\alpha}(Y)",
        explanation:
          "The threshold below which only the worst (1 − α) fraction of outcomes fall. At α = 95%, 95% of simulated outcomes are better than VaR and 5% are worse.",
      },
      {
        label: "Conditional Value at Risk (CVaR / Expected Shortfall)",
        latex: "\\text{CVaR}_{\\alpha}(Y) = \\mathbb{E}\\!\\left[Y \\mid Y \\le \\text{VaR}_{\\alpha}(Y)\\right]",
        explanation:
          "The average of all outcomes that fall in the worst (1 − α) tail. Unlike VaR, CVaR captures how extreme a catastrophe is once the threshold is breached.",
      },
    ],
    controls: [
      {
        name: "Confidence Level Selector",
        detail:
          "Choose 90%, 95%, or 99% confidence to inspect progressively deeper tail risk scenarios.",
      },
      {
        name: "Output Variable Selector",
        detail:
          "When your model tracks multiple output equations, select which output's risk profile to evaluate.",
      },
    ],
    readingResults: [
      "Compare VaR and CVaR: a large gap between them signals a 'heavy-tailed' distribution where rare losses can be disproportionately severe.",
      "The Exceedance Chart shows the probability P(Y > x) of surpassing any target threshold x.",
    ],
  },

  sensitivity: {
    title: "Sensitivity & Tornado Analysis — Complete Guide",
    subtitle: "Identifying which uncertain inputs drive the most variation in your model",
    overview: [
      "When a model has multiple random inputs and fixed parameters, Sensitivity Analysis answers a crucial question: which inputs actually matter most? Focusing effort on the top two or three drivers yields far more insight than refining minor inputs.",
      "Quanteon combines One-At-A-Time (OAT) perturbation using Common Random Numbers with Pearson linear correlation and Spearman rank correlation across joint Monte Carlo samples.",
    ],
    flow: [
      { title: "1. Joint Samples", detail: "Draw N scenarios (CRN)", accent: "primary" },
      { title: "2. OAT Shock ±δ", detail: "Shift one input at a time", accent: "accent" },
      { title: "3. Correlations", detail: "Pearson r & Spearman ρ", accent: "secondary" },
      { title: "4. Tornado Rank", detail: "Sort by largest impact", accent: "primary" },
    ],
    equations: [
      {
        label: "Pearson Linear Correlation",
        latex: "r_{X,Y} = \\frac{\\sum_{i=1}^{N}(X_i - \\bar{X})(Y_i - \\bar{Y})}{\\sqrt{\\sum_{i=1}^{N}(X_i - \\bar{X})^2} \\sqrt{\\sum_{i=1}^{N}(Y_i - \\bar{Y})^2}}",
        explanation:
          "Ranges from −1 to +1. Values near +1 mean higher X leads to higher Y; values near −1 mean higher X lowers Y; values near 0 indicate little linear relationship.",
      },
      {
        label: "Variance Contribution Share",
        latex: "V_j = \\frac{r_j^2}{\\sum_{k=1}^{m} r_k^2} \\times 100\\%",
        explanation:
          "Estimates the percentage of total output variance attributable to each input variable j, normalized to sum to 100%.",
      },
    ],
    controls: [
      {
        name: "Perturbation Bandwidth (±%)",
        detail:
          "Sets how much each input is shocked downward and upward around its baseline (from ±5% to ±50%) when computing the Tornado chart bars.",
      },
    ],
    readingResults: [
      "Tornado Chart: Inputs are sorted from largest total swing at the top to smallest at the bottom, forming a tornado silhouette. Red bars show the Low shock impact; green bars show the High shock impact.",
      "Spearman ρ vs Pearson r: If Spearman |ρ| is noticeably larger than Pearson |r|, the relationship between that input and the output is monotonic but curved (nonlinear).",
    ],
  },

  history: {
    title: "Experiment History — Complete Guide",
    subtitle: "Archiving, reloading, exporting, and comparing saved simulation experiments",
    overview: [
      "Experiment History maintains a local archive of simulation models and results that you save from Simulation Studio. This enables reproducible experimentation: you can test a hypothesis, save a snapshot, modify parameters, and compare the two runs side by side.",
    ],
    flow: [
      { title: "1. Save Snapshot", detail: "Model + stats in storage", accent: "primary" },
      { title: "2. Search & Filter", detail: "Find runs by name", accent: "accent" },
      { title: "3. Select Runs", detail: "Check 2+ experiments", accent: "secondary" },
      { title: "4. Compare / Export", detail: "Side-by-side & JSON", accent: "primary" },
    ],
    equations: [
      {
        label: "Relative Change Between Two Experiments",
        latex: "\\Delta_{\\%} = \\frac{\\hat{\\mu}_B - \\hat{\\mu}_A}{|\\hat{\\mu}_A|} \\times 100\\%",
        explanation:
          "Measures the percentage shift in expected output between a baseline experiment A and a modified experiment B.",
      },
    ],
    controls: [
      {
        name: "Search Bar",
        detail: "Filters archived experiments in real time by model name or description.",
      },
      {
        name: "Selection Checkboxes & Compare",
        detail:
          "Check two or more saved runs to inspect their means, standard deviations, and settings side by side in a floating comparison modal.",
      },
      {
        name: "Load / Export JSON / Delete",
        detail:
          "Reload any saved model directly into Simulation Studio, download its full configuration as JSON, or remove obsolete snapshots.",
      },
    ],
    readingResults: [
      "Each card displays the saved mean μ, variable count, iteration count, and sampling method so you can verify reproducibility at a glance.",
    ],
  },

  settings: {
    title: "Settings — Complete Guide",
    subtitle: "Customizing visual themes, default simulation configuration, and local workspace data",
    overview: [
      "Settings controls global workspace preferences stored locally in your browser. Changes to color themes take effect immediately across all glass panels, modals, sliders, and charts.",
    ],
    flow: [
      { title: "1. Choose Theme", detail: "Dark neon or Arctic glass", accent: "primary" },
      { title: "2. Engine Defaults", detail: "Iterations, seed, CI level", accent: "accent" },
      { title: "3. Persist Locally", detail: "Saved in localStorage", accent: "secondary" },
    ],
    equations: [
      {
        label: "Confidence Interval Critical Value",
        latex: "z_{\\alpha/2} = \\Phi^{-1}\\!\\left(1 - \\frac{1 - \\alpha}{2}\\right)",
        explanation:
          "Your default confidence level α (e.g. 95% → z = 1.96, 99% → z = 2.576) sets the width of confidence bands across Studio and Risk Analysis.",
      },
    ],
    controls: [
      {
        name: "Color Theme Cards",
        detail:
          "Switch between Cyber Cyan, Synthwave Violet, Emerald Matrix, Solar Amber, and Arctic Glass (light mode).",
      },
      {
        name: "Default Engine Settings",
        detail:
          "Configure default iteration counts, confidence levels, and sampling methods for new runs.",
      },
    ],
    readingResults: [
      "All preferences are saved purely on your device; no personal settings are transmitted to external servers.",
    ],
  },

  portfolio: {
    title: "Portfolio — Complete Guide",
    subtitle: "Modern Portfolio Theory, Risk Parity, Hierarchical Risk Parity, and Efficient Frontier",
    overview: [
      "Portfolio optimization answers how to divide capital across multiple assets (such as equities, bonds, commodities, and crypto) to achieve the strongest return for a given level of risk. Because assets do not move in lockstep, combining them reduces overall volatility through diversification.",
      "This workbench runs quantitative solvers from @quanteon/core to compute optimal weights, trace the Efficient Frontier, and inspect risk attribution.",
    ],
    flow: [
      { title: "1. Asset Inputs", detail: "Expected returns μ & cov Σ", accent: "primary" },
      { title: "2. Optimization Solver", detail: "MVO, MinVar, Sharpe, ERC", accent: "accent" },
      { title: "3. Portfolio Weights", detail: "Sum w_i = 1, w_i ≥ 0", accent: "secondary" },
      { title: "4. Frontier & Risk", detail: "Return vs volatility curve", accent: "primary" },
    ],
    equations: [
      {
        label: "Portfolio Expected Return & Volatility",
        latex: "\\mu_p = \\mathbf{w}^\\top \\boldsymbol{\\mu}, \\qquad \\sigma_p = \\sqrt{\\mathbf{w}^\\top \\boldsymbol{\\Sigma} \\mathbf{w}}",
        explanation:
          "w is the vector of asset weights, μ is the vector of expected asset returns, and Σ is the covariance matrix capturing how pairs of assets move together.",
      },
      {
        label: "Sharpe Ratio (Risk-Adjusted Return)",
        latex: "\\text{SR} = \\frac{\\mu_p - r_f}{\\sigma_p}",
        explanation:
          "Measures excess return earned per unit of volatility above the risk-free interest rate r_f. Higher Sharpe ratios indicate more efficient portfolios.",
      },
    ],
    controls: [
      {
        name: "Optimization Method Tabs",
        detail:
          "Compare Maximum Sharpe (best risk-adjusted return), Minimum Variance (lowest possible volatility), Risk Parity / Equal Risk Contribution (each asset contributes equally to total risk), and Equal Weight baselines.",
      },
      {
        name: "Risk-Free Rate & Constraints",
        detail:
          "Adjust the risk-free rate r_f and weight bounds to observe how allocations shift across defensive and growth assets.",
      },
    ],
    readingResults: [
      "Efficient Frontier Chart: Each point represents an optimal portfolio. Moving up-right increases expected return at the cost of higher volatility; points below the curve are suboptimal.",
      "Weight Allocation Bars: Show the exact percentage of capital assigned to each asset class.",
    ],
  },

  backtest: {
    title: "Backtesting — Complete Guide",
    subtitle: "Event-driven strategy replay, L2 order book matching, and Almgren-Chriss execution cost",
    overview: [
      "Before deploying any trading rule with real money, quantitative researchers replay it on historical or simulated price bars to evaluate how it would have performed — including realistic brokerage commissions, bid-ask spread, and market impact (slippage).",
      "This page runs @quanteon/backtest's event-driven engine, simulating order execution, portfolio cash/position tracking, and optimal trade slicing via the Almgren-Chriss model.",
    ],
    flow: [
      { title: "1. Market Bars", detail: "OHLCV price sequence", accent: "primary" },
      { title: "2. Strategy Signal", detail: "Momentum / Mean-Reversion", accent: "accent" },
      { title: "3. Order & Fill Model", detail: "Spread, fees & slippage", accent: "secondary" },
      { title: "4. Equity & Drawdown", detail: "Sharpe, PnL, Max DD", accent: "primary" },
    ],
    equations: [
      {
        label: "Maximum Drawdown (Peak-to-Trough Loss)",
        latex: "\\text{MDD} = \\max_{t} \\left(\\frac{\\max_{s \\le t} E_s - E_t}{\\max_{s \\le t} E_s}\\right)",
        explanation:
          "Measures the worst percentage drop from a previous equity high E_s to a subsequent low E_t — a key measure of psychological and financial survivability.",
      },
      {
        label: "Almgren-Chriss Market Impact Cost",
        latex: "\\text{Impact}(v) = \\gamma \\cdot Q + \\eta \\cdot v",
        explanation:
          "Large orders move market prices against you: γ·Q models permanent price shift from total size Q, while η·v models temporary slippage from trading speed v.",
      },
    ],
    controls: [
      {
        name: "Strategy Parameters & Execution Controls",
        detail:
          "Adjust lookback windows, transaction fee basis points, and liquidation horizon to see how realistic trading friction affects net returns.",
      },
    ],
    readingResults: [
      "Equity Curve: Plots total portfolio value (cash + open positions) over time. Compare its smoothness against the Drawdown curve beneath it.",
      "Almgren-Chriss Schedule: Shows how an institutional order is sliced across time intervals to balance market impact against price volatility risk.",
    ],
  },

  data: {
    title: "Market Data — Complete Guide",
    subtitle: "Live market data providers, synthetic stochastic price models, and technical features",
    overview: [
      "Quantitative models require clean, time-ordered price and volume bars (Open, High, Low, Close, Volume — OHLCV). Market Data lets you either stream real daily candles from live providers (such as Binance and Coinbase) or generate realistic synthetic price histories using stochastic differential equations.",
      "Every dataset is automatically processed through @quanteon/data's FeatureStore to compute rolling technical indicators without look-ahead bias.",
    ],
    flow: [
      { title: "1. Data Source", detail: "Live REST or Synthetic SDE", accent: "primary" },
      { title: "2. OHLCV Bars", detail: "Normalized price series", accent: "accent" },
      { title: "3. FeatureStore", detail: "VWAP-14, RSI-14, Vol", accent: "secondary" },
      { title: "4. Visual Stream", detail: "Price, Volume & RSI charts", accent: "primary" },
    ],
    equations: [
      {
        label: "Geometric Brownian Motion (Synthetic Price Process)",
        latex: "S_{t+\\Delta t} = S_t \\exp\\!\\left(\\left(\\mu - \\frac{1}{2}\\sigma^2\\right)\\Delta t + \\sigma\\sqrt{\\Delta t}\\,Z_t\\right)",
        explanation:
          "Models asset prices with constant drift μ (average trend) and volatility σ (random fluctuations driven by standard normal shocks Z_t). Heston adds stochastic volatility; Merton adds sudden price jumps.",
      },
      {
        label: "14-Period Relative Strength Index (RSI)",
        latex: "\\text{RSI} = 100 - \\frac{100}{1 + \\text{RS}}, \\qquad \\text{RS} = \\frac{\\text{Average Gain}_{14}}{\\text{Average Loss}_{14}}",
        explanation:
          "Bounded between 0 and 100. Readings above 70 indicate potentially overbought momentum; readings below 30 indicate oversold conditions.",
      },
    ],
    controls: [
      {
        name: "Data Providers Grid",
        detail:
          "Click any provider card (e.g. Binance Public, Coinbase Public) to switch immediately from synthetic data to that provider's live market bars. Click Back to Synthetic to return to generator mode.",
      },
      {
        name: "Generator Controls (GBM / Heston / Merton)",
        detail:
          "Adjust horizon length, annual drift μ, volatility σ, and jump intensity λ to test how different market regimes behave.",
      },
      {
        name: "API Keys Button",
        detail:
          "Optional local storage modal for adding personal API keys for Alpha Vantage, Polygon.io, or Twelve Data.",
      },
    ],
    readingResults: [
      "Price & Volume Chart: Displays the closing price area, the 14-day Volume-Weighted Average Price (VWAP) benchmark line, and volume bars.",
      "14-Day RSI Chart: Dashed red (70) and green (30) reference lines highlight overbought and oversold zones.",
    ],
  },

  research: {
    title: "Research Lab — Complete Guide",
    subtitle: "Rough volatility, path signatures, neural operators, quantum-inspired annealing, and causal DAGs",
    overview: [
      "The Research Lab showcases frontier quantitative finance and mathematical modeling algorithms implemented in @quanteon/core. Each tab isolates a modern research method with interactive controls so you can inspect how it operates.",
    ],
    flow: [
      { title: "1. Select Frontier Model", detail: "Rough Vol, Signatures, FNO, QUBO, Causal", accent: "primary" },
      { title: "2. Configure Hyperparams", detail: "Hurst H, annealing β, depth", accent: "accent" },
      { title: "3. Core Engine Solve", detail: "Exact TypeScript math kernel", accent: "secondary" },
      { title: "4. Inspect Diagnostics", detail: "Trajectories, energy, causal effects", accent: "primary" },
    ],
    equations: [
      {
        label: "Rough Volatility Fractional Kernel (Hurst Exponent H < 0.5)",
        latex: "v_t = v_0 \\exp\\!\\left(\\eta \\int_0^t (t - s)^{H - 1/2} dW_s - \\frac{1}{2}\\eta^2 t^{2H}\\right)",
        explanation:
          "Empirical financial volatility is much rougher than standard Brownian motion (H = 0.5). Lowering H toward 0.1 produces realistic volatility spikes and clusters.",
      },
      {
        label: "QUBO Energy Objective (Simulated Quantum Annealing)",
        latex: "E(\\mathbf{x}) = \\mathbf{x}^\\top Q \\mathbf{x}, \\qquad x_i \\in \\{0, 1\\}",
        explanation:
          "Encodes discrete combinatorial selection problems (such as choosing a subset of assets) as finding the binary vector x that minimizes quadratic energy E(x).",
      },
    ],
    controls: [
      {
        name: "Research Module Tabs",
        detail:
          "Explore Rough Bergomi Volatility, Path Signatures & MMD, Fourier Neural Operators / Neural SDEs, Simulated Quantum Annealing (QUBO), and Double Machine Learning Causal Discovery.",
      },
      {
        name: "Adaptive Stress Hurst Checkbox",
        detail:
          "Enables state-dependent roughness H(v_t) where volatility becomes even rougher during market stress episodes.",
      },
    ],
    readingResults: [
      "Each tab pairs a headline KPI strip with live trajectory, spectrum, energy, or causal-effect charts so you can verify algorithmic convergence visually.",
    ],
  },

  compute: {
    title: "GPU & Compute — Complete Guide",
    subtitle: "Parallel Monte Carlo path generation, workgroup dispatch planning, and throughput profiling",
    overview: [
      "Large-scale quantitative simulations can require millions of random numbers and path evaluations. The GPU & Compute page benchmarks @quanteon/gpu's parallel Monte Carlo path generator, measuring execution latency, throughput (paths per second), and the resulting terminal price distribution.",
    ],
    flow: [
      { title: "1. Configure Batch", detail: "N paths × T steps, σ", accent: "primary" },
      { title: "2. Dispatch Planner", detail: "Calculate workgroup grid", accent: "accent" },
      { title: "3. Path Kernel", detail: "Generate S_T across paths", accent: "secondary" },
      { title: "4. Reduction & Hist", detail: "Mean, StdDev & bell curve", accent: "primary" },
    ],
    equations: [
      {
        label: "Terminal Asset Value Under GBM",
        latex: "S_T = S_0 \\exp\\!\\left(\\left(\\mu - \\frac{1}{2}\\sigma^2\\right)T + \\sigma\\sqrt{T}\\,Z\\right), \\quad Z \\sim \\mathcal{N}(0, 1)",
        explanation:
          "Starting from S_0 = 100, each path steps forward T = nSteps / 252 years. Because returns compound multiplicatively, terminal values S_T follow a right-skewed Log-Normal distribution.",
      },
      {
        label: "Throughput Metric",
        latex: "\\text{Throughput} = \\frac{N_{\\text{paths}}}{t_{\\text{elapsed}}}",
        explanation:
          "Measures how many complete stochastic paths the compute kernel evaluates per second.",
      },
    ],
    controls: [
      {
        name: "Simulated Paths, Time Steps & Volatility (σ)",
        detail:
          "Adjust workload size and volatility, then click Run Kernel Benchmark to measure execution speed and regenerate the terminal distribution.",
      },
    ],
    readingResults: [
      "Kernel Terminal Value Distribution: Should form a smooth, slightly right-skewed bell curve centered near S_0 · exp(μT) ≈ 101.2. Increasing volatility σ widens the bell curve.",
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
              <div
                className="text-xs font-bold"
                style={{ color: colorVar }}
              >
                {step.title}
              </div>
              <div className="mt-0.5 text-[11px] text-[var(--q-text-muted)]">
                {step.detail}
              </div>
            </div>
            {idx < steps.length - 1 && (
              <div className="flex items-center justify-center text-[var(--q-text-dim)] shrink-0">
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
            Close Guide
          </NeonButton>
        </div>
      }
    >
      <div className="flex flex-col gap-5 text-xs sm:text-sm leading-relaxed">
        {/* Executive Overview */}
        <section className="flex flex-col gap-2">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
            <Sparkles className="h-3.5 w-3.5" />
            Conceptual Overview
          </div>
          {guide.overview.map((para, i) => (
            <p key={i} className="text-[var(--q-text)]/90 text-xs sm:text-[13px]">
              {para}
            </p>
          ))}
        </section>

        {/* Visual Process Flow Diagram */}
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

        {/* Interactive Controls */}
        <section className="flex flex-col gap-2.5">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-secondary)]">
            <Sliders className="h-3.5 w-3.5" />
            Controls & Parameters
          </div>
          <div className="grid grid-cols-1 gap-2">
            {guide.controls.map((ctrl) => (
              <div
                key={ctrl.name}
                className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3.5 py-2.5"
              >
                <div className="text-xs font-semibold text-[var(--q-primary)]">
                  {ctrl.name}
                </div>
                <div className="mt-0.5 text-[12px] text-[var(--q-text-muted)]">
                  {ctrl.detail}
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* How to Read Charts & Metrics */}
        <section className="flex flex-col gap-2">
          <div className="flex items-center gap-2 text-[11px] font-bold uppercase tracking-wider text-[var(--q-primary)]">
            <BookOpen className="h-3.5 w-3.5" />
            Interpreting the Visualizations
          </div>
          <ul className="list-disc pl-5 space-y-1.5 text-[12px] text-[var(--q-text-muted)]">
            {guide.readingResults.map((tip, i) => (
              <li key={i}>{tip}</li>
            ))}
          </ul>
        </section>
      </div>
    </FloatingModal>
  );
};
