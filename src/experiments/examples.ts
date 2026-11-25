/**
 * Built-in Library of 10 Production Example Experiments for QUANTEON
 */

import type { ExperimentModel } from '../types';

export const EXAMPLE_EXPERIMENTS: ExperimentModel[] = [
  // 1. Estimating Pi using Monte Carlo Integration
  {
    id: 'example-pi-estimation',
    name: 'Estimating π via Monte Carlo Integration',
    description: 'Estimates the mathematical constant π by uniformly sampling coordinates in the unit square [0, 1]² and evaluating the proportion falling inside the quarter circle: x² + y² ≤ 1. π ≈ 4 · (Points Inside) / N.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-x',
        name: 'X Coordinate',
        symbol: 'x',
        distribution: 'uniform',
        parameters: { min: 0, max: 1 },
        description: 'Uniform random horizontal coordinate in [0, 1]',
      },
      {
        id: 'var-y',
        name: 'Y Coordinate',
        symbol: 'y',
        distribution: 'uniform',
        parameters: { min: 0, max: 1 },
        description: 'Uniform random vertical coordinate in [0, 1]',
      },
    ],
    parameters: [
      {
        id: 'param-multiplier',
        name: 'Circle Area Multiplier',
        symbol: 'scale',
        value: 4,
        description: 'Area scaling factor for full circle from quarter circle',
      },
    ],
    expressions: [
      {
        id: 'expr-dist-sq',
        name: 'Radial Distance Squared',
        symbol: 'r2',
        formula: 'x^2 + y^2',
        dependencies: ['x', 'y'],
        description: 'Squared Euclidean distance from origin',
      },
      {
        id: 'expr-pi-sample',
        name: 'Pi Estimator Indicator',
        symbol: 'pi_est',
        formula: 'scale * (1 / (1 + exp((r2 - 1) * 1000)))', // Smooth indicator: 4 if r2 <= 1 else 0
        dependencies: ['r2', 'scale'],
        description: 'Estimated contribution to π per sample',
      },
    ],
    outputVariables: [
      {
        id: 'out-pi',
        name: 'Estimated Value of π',
        symbol: 'pi_est',
        expressionId: 'expr-pi-sample',
        description: 'Mean of this output converges to π ≈ 3.14159265',
      },
    ],
  },

  // 2. Numerical Integration: Standard Normal Tail Integral
  {
    id: 'example-numerical-integration',
    name: 'Numerical Integration: Runge / Gaussian Curve',
    description: 'Computes the definite integral of f(x) = 4 / (1 + x²) on x ∈ [0, 1], whose analytical value is exactly π. Demonstrates Monte Carlo quadrature and error reduction.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-u',
        name: 'Uniform Integration Variable',
        symbol: 'u',
        distribution: 'uniform',
        parameters: { min: 0, max: 1 },
        description: 'Sample point along integration interval [0, 1]',
      },
    ],
    parameters: [
      {
        id: 'param-coeff',
        name: 'Numerator Coefficient',
        symbol: 'k',
        value: 4,
        description: 'Coefficient in 4 / (1 + x²)',
      },
    ],
    expressions: [
      {
        id: 'expr-integrand',
        name: 'Integrand Value',
        symbol: 'fx',
        formula: 'k / (1 + u^2)',
        dependencies: ['u', 'k'],
        description: 'f(u) = 4 / (1 + u²)',
      },
    ],
    outputVariables: [
      {
        id: 'out-integral',
        name: 'Integral Value',
        symbol: 'fx',
        expressionId: 'expr-integrand',
        description: 'Expected value is exactly π (3.14159...)',
      },
    ],
  },

  // 3. Portfolio Loss Distribution
  {
    id: 'example-portfolio-loss',
    name: 'Multi-Asset Portfolio Loss & Value-at-Risk',
    description: 'Models portfolio returns under correlated stochastic market shocks across equities, fixed income, and commodities. Computes Value at Risk (VaR) and Conditional VaR (CVaR).',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-equity-return',
        name: 'Equity Return Shock',
        symbol: 'r_eq',
        distribution: 'normal',
        parameters: { mean: 0.08, stdDev: 0.18 },
        description: 'Annual return on diversified equities',
      },
      {
        id: 'var-bond-return',
        name: 'Bond Return Shock',
        symbol: 'r_bnd',
        distribution: 'normal',
        parameters: { mean: 0.035, stdDev: 0.06 },
        description: 'Annual return on corporate/treasury bonds',
      },
      {
        id: 'var-commodity-return',
        name: 'Commodity Return Shock',
        symbol: 'r_cmd',
        distribution: 'student-t',
        parameters: { df: 4 },
        description: 'Fat-tailed return on commodity futures',
      },
    ],
    parameters: [
      { id: 'param-w-eq', name: 'Equity Weight', symbol: 'w_eq', value: 0.50, description: '50% Allocation' },
      { id: 'param-w-bnd', name: 'Bond Weight', symbol: 'w_bnd', value: 0.35, description: '35% Allocation' },
      { id: 'param-w-cmd', name: 'Commodity Weight', symbol: 'w_cmd', value: 0.15, description: '15% Allocation' },
      { id: 'param-capital', name: 'Total Capital ($M)', symbol: 'capital', value: 100, description: 'Portfolio size' },
    ],
    expressions: [
      {
        id: 'expr-total-return',
        name: 'Weighted Portfolio Return',
        symbol: 'port_return',
        formula: 'w_eq * r_eq + w_bnd * r_bnd + w_cmd * (0.05 + 0.12 * r_cmd)',
        dependencies: ['w_eq', 'r_eq', 'w_bnd', 'r_bnd', 'w_cmd', 'r_cmd'],
        description: 'Composite portfolio rate of return',
      },
      {
        id: 'expr-pnl',
        name: 'Portfolio Profit/Loss ($M)',
        symbol: 'pnl',
        formula: 'capital * port_return',
        dependencies: ['capital', 'port_return'],
        description: 'Net dollar earnings or deficit',
      },
      {
        id: 'expr-loss',
        name: 'Loss ($M)',
        symbol: 'loss',
        formula: '-pnl',
        dependencies: ['pnl'],
        description: 'Positive loss quantity for VaR estimation',
      },
    ],
    outputVariables: [
      { id: 'out-pnl', name: 'Portfolio P&L ($M)', symbol: 'pnl', expressionId: 'expr-pnl' },
      { id: 'out-loss', name: 'Portfolio Loss ($M)', symbol: 'loss', expressionId: 'expr-loss' },
    ],
  },

  // 4. Insurance Claim Frequency and Severity (Compound Poisson-Lognormal)
  {
    id: 'example-insurance-claims',
    name: 'Insurance Aggregate Claim Frequency & Severity',
    description: 'Classical actuarial collective risk model: claim counts follow a Poisson distribution while individual claim amounts follow a heavy-tailed Log-normal distribution.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-num-claims',
        name: 'Claim Frequency (N)',
        symbol: 'num_claims',
        distribution: 'poisson',
        parameters: { lambda: 12 },
        description: 'Number of policy claims per fiscal period',
      },
      {
        id: 'var-avg-severity',
        name: 'Average Claim Severity ($k)',
        symbol: 'severity',
        distribution: 'lognormal',
        parameters: { mean: 2.5, stdDev: 0.8 },
        description: 'Log-normal claim amount in thousands of dollars',
      },
    ],
    parameters: [
      { id: 'param-deductible', name: 'Insurer Retention Threshold', symbol: 'deductible', value: 10, description: 'Deductible limit' },
      { id: 'param-premium', name: 'Collected Premium Pool ($k)', symbol: 'premium', value: 300, description: 'Revenues collected' },
    ],
    expressions: [
      {
        id: 'expr-aggregate-claims',
        name: 'Total Aggregate Claims ($k)',
        symbol: 'total_claims',
        formula: 'num_claims * severity',
        dependencies: ['num_claims', 'severity'],
        description: 'Compound claim total S = Σ X_i',
      },
      {
        id: 'expr-underwriting-profit',
        name: 'Net Underwriting Profit ($k)',
        symbol: 'net_profit',
        formula: 'premium - total_claims',
        dependencies: ['premium', 'total_claims'],
        description: 'Surplus after honoring claims',
      },
    ],
    outputVariables: [
      { id: 'out-agg-claims', name: 'Total Claims ($k)', symbol: 'total_claims', expressionId: 'expr-aggregate-claims' },
      { id: 'out-profit', name: 'Underwriting Profit ($k)', symbol: 'net_profit', expressionId: 'expr-underwriting-profit' },
    ],
  },

  // 5. Queue Waiting Time Simulation (M/M/1 Queue)
  {
    id: 'example-queue-waiting',
    name: 'M/M/1 Server Queue Waiting Time & Congestion',
    description: 'Simulates queuing latency and queue server utilization with Markovian Poisson arrival rates and exponential service times.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-interarrival',
        name: 'Inter-arrival Time (mins)',
        symbol: 't_arr',
        distribution: 'exponential',
        parameters: { rate: 0.5 }, // 1 every 2 minutes
        description: 'Time between consecutive customer arrivals',
      },
      {
        id: 'var-service-time',
        name: 'Service Duration (mins)',
        symbol: 't_srv',
        distribution: 'exponential',
        parameters: { rate: 0.75 }, // 1 every 1.33 minutes
        description: 'Time spent being processed at the counter',
      },
    ],
    parameters: [
      { id: 'param-traffic-load', name: 'Baseline Server Capacity', symbol: 'capacity', value: 1.0, description: 'Single server' },
    ],
    expressions: [
      {
        id: 'expr-wait-time',
        name: 'Estimated Queue Delay',
        symbol: 'wait_time',
        formula: 'max(0, t_srv - t_arr)',
        dependencies: ['t_srv', 't_arr'],
        description: 'Lindley recursive delay component',
      },
      {
        id: 'expr-total-time',
        name: 'Total System Time',
        symbol: 'total_system_time',
        formula: 'wait_time + t_srv',
        dependencies: ['wait_time', 't_srv'],
        description: 'Customer dwell time from arrival to exit',
      },
    ],
    outputVariables: [
      { id: 'out-wait', name: 'Waiting Delay (mins)', symbol: 'wait_time', expressionId: 'expr-wait-time' },
      { id: 'out-total-time', name: 'Total System Time (mins)', symbol: 'total_system_time', expressionId: 'expr-total-time' },
    ],
  },

  // 6. Manufacturing Defect Probability (Tolerance Stack-up)
  {
    id: 'example-tolerance-stackup',
    name: 'Manufacturing Dimensional Tolerance Stack-up',
    description: 'Simulates precision mechanical assembly tolerances across 3 cascaded precision parts. Evaluates clearance gap and defect probability.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-dim-a',
        name: 'Component A Thickness (mm)',
        symbol: 'a',
        distribution: 'normal',
        parameters: { mean: 25.0, stdDev: 0.08 },
        description: 'Machined casing bracket',
      },
      {
        id: 'var-dim-b',
        name: 'Component B Gasket (mm)',
        symbol: 'b',
        distribution: 'uniform',
        parameters: { min: 4.85, max: 5.15 },
        description: 'Elastomer sealing ring',
      },
      {
        id: 'var-dim-c',
        name: 'Component C Spacer (mm)',
        symbol: 'c',
        distribution: 'normal',
        parameters: { mean: 15.0, stdDev: 0.05 },
        description: 'Hardened steel pin',
      },
    ],
    parameters: [
      { id: 'param-housing', name: 'Housing Cavity Slot (mm)', symbol: 'housing', value: 45.4, description: 'Allowed enclosure length' },
    ],
    expressions: [
      {
        id: 'expr-stack-total',
        name: 'Total Stack Height',
        symbol: 'stack_height',
        formula: 'a + b + c',
        dependencies: ['a', 'b', 'c'],
        description: 'Sum of component dimensions',
      },
      {
        id: 'expr-clearance',
        name: 'Assembly Clearance Gap (mm)',
        symbol: 'clearance',
        formula: 'housing - stack_height',
        dependencies: ['housing', 'stack_height'],
        description: 'Free margin (Defect occurs if clearance < 0)',
      },
    ],
    outputVariables: [
      { id: 'out-clearance', name: 'Clearance Gap (mm)', symbol: 'clearance', expressionId: 'expr-clearance' },
      { id: 'out-stack', name: 'Stack Height (mm)', symbol: 'stack_height', expressionId: 'expr-stack-total' },
    ],
  },

  // 7. Project Completion Time Estimation (PERT / CPM)
  {
    id: 'example-pert-project-time',
    name: 'Project Schedule Risk (PERT Network)',
    description: 'Estimates the completion distribution of a complex multi-task engineering project with parallel critical paths using Triangular distributions (optimistic, mode, pessimistic).',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-task-arch',
        name: 'Architecture & Design (days)',
        symbol: 't_arch',
        distribution: 'triangular',
        parameters: { min: 10, mode: 15, max: 25 },
        description: 'System specification and architecture phase',
      },
      {
        id: 'var-task-backend',
        name: 'Backend Core Build (days)',
        symbol: 't_back',
        distribution: 'triangular',
        parameters: { min: 20, mode: 35, max: 60 },
        description: 'API and numerical solver implementation',
      },
      {
        id: 'var-task-frontend',
        name: 'Frontend UI/UX Build (days)',
        symbol: 't_front',
        distribution: 'triangular',
        parameters: { min: 15, mode: 25, max: 45 },
        description: 'Interface panels and visualization views',
      },
      {
        id: 'var-task-testing',
        name: 'QA & Certification (days)',
        symbol: 't_qa',
        distribution: 'triangular',
        parameters: { min: 10, mode: 18, max: 30 },
        description: 'Benchmarking and mathematical tests',
      },
    ],
    parameters: [],
    expressions: [
      {
        id: 'expr-parallel-max',
        name: 'Parallel Dev Duration',
        symbol: 't_dev',
        formula: 'max(t_back, t_front)',
        dependencies: ['t_back', 't_front'],
        description: 'Max of concurrent backend and frontend paths',
      },
      {
        id: 'expr-total-project-duration',
        name: 'Total Project Duration (days)',
        symbol: 'total_days',
        formula: 't_arch + t_dev + t_qa',
        dependencies: ['t_arch', 't_dev', 't_qa'],
        description: 'Critical path completion time',
      },
    ],
    outputVariables: [
      { id: 'out-days', name: 'Project Completion Days', symbol: 'total_days', expressionId: 'expr-total-project-duration' },
    ],
  },

  // 8. Reliability and Component Failure Simulation
  {
    id: 'example-system-reliability',
    name: 'Redundant System Failure Time (Weibull Reliability)',
    description: 'Models the time-to-failure (TTF) of an avionics system with redundant parallel backup modules following Weibull wear-out and degradation dynamics.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-subsystem-1',
        name: 'Primary Module TTF (hrs)',
        symbol: 'ttf_1',
        distribution: 'weibull',
        parameters: { shape: 1.8, scale: 5000 },
        description: 'Primary sensor unit operating hours',
      },
      {
        id: 'var-subsystem-2',
        name: 'Secondary Standby TTF (hrs)',
        symbol: 'ttf_2',
        distribution: 'weibull',
        parameters: { shape: 1.8, scale: 5000 },
        description: 'Redundant backup unit operating hours',
      },
    ],
    parameters: [
      { id: 'param-mission-hrs', name: 'Target Mission Lifetime (hrs)', symbol: 'mission_hrs', value: 4000, description: 'Inspection cycle' },
    ],
    expressions: [
      {
        id: 'expr-parallel-ttf',
        name: 'Redundant System TTF (hrs)',
        symbol: 'system_ttf',
        formula: 'max(ttf_1, ttf_2)',
        dependencies: ['ttf_1', 'ttf_2'],
        description: 'System operates as long as at least 1 unit functions',
      },
      {
        id: 'expr-safety-margin',
        name: 'Mission Safety Margin (hrs)',
        symbol: 'safety_margin',
        formula: 'system_ttf - mission_hrs',
        dependencies: ['system_ttf', 'mission_hrs'],
        description: 'Buffer hours remaining (failure if negative)',
      },
    ],
    outputVariables: [
      { id: 'out-sys-ttf', name: 'System Lifespan (hrs)', symbol: 'system_ttf', expressionId: 'expr-parallel-ttf' },
      { id: 'out-margin', name: 'Safety Margin (hrs)', symbol: 'safety_margin', expressionId: 'expr-safety-margin' },
    ],
  },

  // 9. Stock Price Geometric Brownian Motion (GBM)
  {
    id: 'example-gbm-stock-price',
    name: 'Stock Price Terminal Distribution (Geometric Brownian Motion)',
    description: 'Black-Scholes-Merton terminal asset price dynamics: S_T = S_0 · exp((μ - σ²/2)T + σ√T · Z) with log-normal asset price distribution.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-gaussian-shock',
        name: 'Standard Normal Shock',
        symbol: 'z',
        distribution: 'normal',
        parameters: { mean: 0, stdDev: 1 },
        description: 'Standard Brownian increment Z ~ N(0, 1)',
      },
    ],
    parameters: [
      { id: 'param-s0', name: 'Initial Stock Price ($)', symbol: 's0', value: 100, description: 'Spot price S_0' },
      { id: 'param-mu', name: 'Drift Rate (μ)', symbol: 'mu', value: 0.10, description: '10% Expected annual return' },
      { id: 'param-sigma', name: 'Volatility (σ)', symbol: 'sigma', value: 0.25, description: '25% Annualized volatility' },
      { id: 'param-time', name: 'Horizon Time (Years)', symbol: 't', value: 1.0, description: '1 Year horizon' },
    ],
    expressions: [
      {
        id: 'expr-drift-term',
        name: 'Log-Drift Adjustment',
        symbol: 'drift',
        formula: '(mu - 0.5 * sigma^2) * t',
        dependencies: ['mu', 'sigma', 't'],
        description: 'Ito-drift correction term',
      },
      {
        id: 'expr-vol-term',
        name: 'Diffusion Shock',
        symbol: 'diffusion',
        formula: 'sigma * sqrt(t) * z',
        dependencies: ['sigma', 't', 'z'],
        description: 'Stochastic diffusion displacement',
      },
      {
        id: 'expr-terminal-price',
        name: 'Terminal Stock Price S_T ($)',
        symbol: 'st',
        formula: 's0 * exp(drift + diffusion)',
        dependencies: ['s0', 'drift', 'diffusion'],
        description: 'Simulated terminal stock price',
      },
    ],
    outputVariables: [
      { id: 'out-st', name: 'Terminal Price S_T ($)', symbol: 'st', expressionId: 'expr-terminal-price' },
    ],
  },

  // 10. Epidemic Spread (Stochastic SIR Model)
  {
    id: 'example-epidemic-sir',
    name: 'Epidemiological Outbreak Severity (Stochastic SIR)',
    description: 'Evaluates peak infected fraction and total outbreak size given uncertainty in the basic reproduction number R_0, transmission rate β, and recovery rate γ.',
    createdAt: Date.now(),
    updatedAt: Date.now(),
    version: 1,
    variables: [
      {
        id: 'var-r0',
        name: 'Basic Reproduction Number (R₀)',
        symbol: 'r0',
        distribution: 'gamma',
        parameters: { shape: 5, scale: 0.5 }, // Mean 2.5
        description: 'Average secondary infections per index case',
      },
      {
        id: 'var-infectious-period',
        name: 'Infectious Period (days)',
        symbol: 'days_inf',
        distribution: 'weibull',
        parameters: { shape: 2.2, scale: 8.0 },
        description: 'Duration a host remains contagious',
      },
    ],
    parameters: [
      { id: 'param-pop-size', name: 'Susceptible Population Size', symbol: 'pop', value: 100000, description: 'Community population' },
    ],
    expressions: [
      {
        id: 'expr-herd-threshold',
        name: 'Herd Immunity Threshold Fraction',
        symbol: 'hit',
        formula: 'max(0, 1 - 1 / r0)',
        dependencies: ['r0'],
        description: 'Fraction requiring immunity: 1 - 1/R₀',
      },
      {
        id: 'expr-peak-infected',
        name: 'Estimated Peak Active Cases',
        symbol: 'peak_cases',
        formula: 'pop * (0.25 * max(0, r0 - 1) / r0)',
        dependencies: ['pop', 'r0'],
        description: 'Maximum concurrent hospital burden',
      },
      {
        id: 'expr-total-infected',
        name: 'Total Cumulative Infections',
        symbol: 'total_infected',
        formula: 'pop * hit',
        dependencies: ['pop', 'hit'],
        description: 'Attack rate at epidemic conclusion',
      },
    ],
    outputVariables: [
      { id: 'out-peak', name: 'Peak Active Cases', symbol: 'peak_cases', expressionId: 'expr-peak-infected' },
      { id: 'out-total-inf', name: 'Total Cumulative Infections', symbol: 'total_infected', expressionId: 'expr-total-infected' },
    ],
  },
];

export function getExampleExperiment(id: string): ExperimentModel | undefined {
  return EXAMPLE_EXPERIMENTS.find((e) => e.id === id);
}
