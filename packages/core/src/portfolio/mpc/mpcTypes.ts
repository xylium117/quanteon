/**
 * Multi-Period Portfolio Optimization & Model Predictive Control Types
 * Types for MPC-based portfolio optimization with transaction costs
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  FactorModel as BaseFactorModel,
} from "../types";

/** Re-export branded types for MPC module */
export type { Weights, CovarianceMatrix, ExpectedReturns };

/** Re-export FactorModel from portfolio types */
export type { BaseFactorModel as FactorModel };

/**
 * Transaction cost model types
 */
export type TransactionCostModelType =
  | "linear"
  | "quadratic"
  | "almgren-chriss"
  | "square-root"
  | "piecewise-linear"
  | "market-impact";

/**
 * Transaction cost configuration
 */
export interface TransactionCostConfig {
  type: TransactionCostModelType;
  /** Linear cost coefficient (basis points) */
  linearCostBps?: number;
  /** Quadratic cost coefficient */
  quadraticCost?: number;
  /** Almgren-Chriss parameters */
  almgrenChriss?: {
    /** Permanent impact coefficient */
    permanentImpact: number;
    /** Temporary impact coefficient */
    temporaryImpact: number;
    /** Risk aversion parameter */
    riskAversion: number;
    /** Time horizon in periods */
    timeHorizon: number;
  };
  /** Square-root model parameters */
  squareRoot?: {
    /** Market impact coefficient */
    impactCoeff: number;
    /** Daily volume (for participation rate) */
    dailyVolume: number;
    /** Participation rate cap */
    maxParticipationRate: number;
  };
  /** Piecewise linear cost */
  piecewiseLinear?: {
    /** Breakpoints in basis points */
    breakpoints: number[];
    /** Cost rates for each segment (bps) */
    rates: number[];
  };
  /** Market impact model */
  marketImpact?: {
    /** Volatility */
    volatility: number;
    /** Average daily volume */
    adv: number;
    /** Spread in basis points */
    spreadBps: number;
  };
}

/**
 * Multi-period optimization configuration
 */
export interface MultiPeriodConfig {
  /** Number of periods in the horizon */
  horizon: number;
  /** Rebalancing frequency (periods between rebalances) */
  rebalanceFrequency: number;
  /** Initial portfolio weights */
  initialWeights: Weights;
  /** Target portfolio weights (if tracking) */
  targetWeights?: Weights;
  /** Expected returns per period [horizon x nAssets] */
  expectedReturns: ExpectedReturns[];
  /** Covariance matrices per period [horizon x nAssets x nAssets] */
  covariances: CovarianceMatrix[];
  /** Risk aversion parameter */
  riskAversion: number;
  /** Transaction cost configuration */
  transactionCosts: TransactionCostConfig;
  /** Constraints */
  constraints?: {
    /** Maximum weight per asset */
    maxWeight?: number;
    /** Minimum weight per asset */
    minWeight?: number;
    /** Maximum leverage (sum of absolute weights) */
    maxLeverage?: number;
    /** Maximum turnover per period */
    maxTurnover?: number;
    /** Long-only constraint */
    longOnly?: boolean;
    /** Factor exposure limits [nFactors x 2] */
    factorExposureLimits?: number[][];
    /** Factor loadings [nAssets x nFactors] */
    factorLoadings?: number[][];
  };
  /** Terminal penalty for deviation from target */
  terminalPenalty?: number;
  /** Whether to allow short positions */
  allowShort?: boolean;
  /** Solver options */
  solverOptions?: {
    /** Solver type */
    type: "qp" | "grad" | "admm" | "ipm";
    /** Maximum iterations */
    maxIterations?: number;
    /** Convergence tolerance */
    tolerance?: number;
    /** ADMM penalty parameter */
    rho?: number;
    /** Verbose output */
    verbose?: boolean;
  };
}

/**
 * MPC configuration
 */
export interface MPCConfig {
  /** Prediction horizon */
  predictionHorizon: number;
  /** Control horizon (receding horizon) */
  controlHorizon: number;
  /** Rebalancing frequency */
  rebalanceFrequency: number;
  /** Current portfolio weights */
  currentWeights: Weights;
  /** Expected returns forecast [predictionHorizon x nAssets] */
  expectedReturnsForecast: ExpectedReturns[];
  /** Covariance forecast [predictionHorizon x nAssets x nAssets] */
  covarianceForecast: CovarianceMatrix[];
  /** Risk aversion */
  riskAversion: number;
  /** Transaction costs */
  transactionCosts: TransactionCostConfig;
  /** Constraints */
  constraints?: MultiPeriodConfig["constraints"];
  /** Terminal cost weight */
  terminalWeight?: number;
  /** Soft constraint penalty weights */
  softConstraintPenalties?: {
    turnover?: number;
    leverage?: number;
    factorExposure?: number;
  };
  /** Solver options */
  solverOptions?: {
    /** Solver type */
    type: "qp" | "grad" | "admm" | "ipm";
    /** Maximum iterations */
    maxIterations?: number;
    /** Convergence tolerance */
    tolerance?: number;
    /** ADMM penalty parameter */
    rho?: number;
    /** Verbose output */
    verbose?: boolean;
  };
}

/**
 * Single period optimization result
 */
export interface PeriodResult {
  /** Period index */
  period: number;
  /** Optimal weights for this period */
  weights: Weights;
  /** Portfolio return for this period */
  portfolioReturn: number;
  /** Portfolio risk (variance) */
  portfolioRisk: number;
  /** Transaction costs incurred */
  transactionCosts: number;
  /** Turnover */
  turnover: number;
  /** Risk contributions */
  riskContributions?: Weights;
  /** Factor exposures */
  factorExposures?: number[];
}

/**
 * Multi-period optimization result
 */
export interface MultiPeriodResult {
  /** Optimal weights trajectory [horizon x nAssets] */
  weightsTrajectory: Weights[];
  /** Period-by-period results */
  periodResults: PeriodResult[];
  /** Total portfolio return over horizon */
  totalReturn: number;
  /** Total transaction costs */
  totalTransactionCosts: number;
  /** Total turnover */
  totalTurnover: number;
  /** Sharpe ratio over horizon */
  sharpeRatio: number;
  /** Maximum drawdown */
  maxDrawdown: number;
  /** Terminal weights */
  terminalWeights: Weights;
  /** Solver statistics */
  solverStats: {
    iterations: number;
    converged: boolean;
    solveTimeMs: number;
    finalObjective: number;
  };
}

/**
 * MPC result (single step)
 */
export interface MPCResult {
  /** Recommended weights for next period */
  recommendedWeights: Weights;
  /** Full planned trajectory [predictionHorizon x nAssets] */
  plannedTrajectory: Weights[];
  /** Expected returns along trajectory */
  expectedReturns: number[];
  /** Expected risks along trajectory */
  expectedRisks: number[];
  /** Expected transaction costs */
  expectedTransactionCosts: number[];
  /** MPC objective value */
  objectiveValue: number;
  /** Solver statistics */
  solverStats: {
    iterations: number;
    converged: boolean;
    solveTimeMs: number;
  };
  /** Sensitivity analysis */
  sensitivities?: {
    /** d(weights)/d(expectedReturns) */
    wrtReturns?: number[][];
    /** d(weights)/d(covariance) */
    wrtCovariance?: number[][][];
  };
}

/**
 * Rolling MPC backtest result
 */
export interface RollingMPCResult {
  /** Rebalancing dates/periods */
  rebalancePeriods: number[];
  /** Weights at each rebalance [nRebalances x nAssets] */
  rebalanceWeights: Weights[];
  /** Portfolio returns between rebalances */
  periodReturns: number[];
  /** Transaction costs at each rebalance */
  rebalanceCosts: number[];
  /** Turnover at each rebalance */
  rebalanceTurnover: number[];
  /** Cumulative wealth */
  cumulativeWealth: number[];
  /** Performance metrics */
  metrics: {
    annualizedReturn: number;
    annualizedVolatility: number;
    sharpeRatio: number;
    maxDrawdown: number;
    calmarRatio: number;
    totalTransactionCosts: number;
    totalTurnover: number;
    hitRate: number;
  };
}

/**
 * Risk premia strategy configuration
 */
export interface RiskPremiaConfig {
  /** Strategy type */
  strategy: RiskPremiaStrategy;
  /** Factor model (from portfolio/types) */
  factorModel: BaseFactorModel;
  /** Target factor exposures */
  targetExposures: number[];
  /** Risk aversion */
  riskAversion: number;
  /** Transaction costs */
  transactionCosts: TransactionCostConfig;
  /** Constraints */
  constraints?: MultiPeriodConfig["constraints"];
  /** Rebalancing frequency */
  rebalanceFrequency: number;
  /** Lookback window for factor estimation */
  estimationWindow?: number;
}

/**
 * Risk premia strategy types
 */
export type RiskPremiaStrategy =
  | "factor-tilt"
  | "risk-parity"
  | "minimum-variance"
  | "maximum-diversification"
  | "equal-risk-contribution"
  | "factor-momentum"
  | "factor-value"
  | "factor-carry"
  | "factor-quality"
  | "factor-low-vol"
  | "multi-factor"
  | "custom";

/**
 * Risk premia allocation result
 */
export interface RiskPremiaResult {
  /** Optimal weights */
  weights: Weights;
  /** Factor exposures achieved */
  factorExposures: number[];
  /** Risk decomposition */
  riskDecomposition: {
    systematicRisk: number;
    idiosyncraticRisk: number;
    totalRisk: number;
    factorContributions: number[];
  };
  /** Expected return */
  expectedReturn: number;
  /** Expected risk */
  expectedRisk: number;
  /** Sharpe ratio */
  sharpeRatio: number;
  /** Transaction costs to implement */
  implementationCost: number;
  /** Turnover from current weights */
  turnover: number;
}

/**
 * Default configurations
 */
export const DEFAULT_TRANSACTION_COSTS: TransactionCostConfig = {
  type: "linear",
  linearCostBps: 10,
};

export const DEFAULT_MPC_CONFIG: MPCConfig = {
  predictionHorizon: 20,
  controlHorizon: 5,
  rebalanceFrequency: 1,
  currentWeights: new Float64Array(0) as Weights,
  expectedReturnsForecast: [],
  covarianceForecast: [],
  riskAversion: 1.0,
  transactionCosts: DEFAULT_TRANSACTION_COSTS,
  terminalWeight: 0.1,
  softConstraintPenalties: {
    turnover: 10.0,
    leverage: 100.0,
    factorExposure: 50.0,
  },
  solverOptions: {
    type: "qp",
    maxIterations: 1000,
    tolerance: 1e-6,
    rho: 1.0,
    verbose: false,
  },
};

export const DEFAULT_MULTI_PERIOD_CONFIG: MultiPeriodConfig = {
  horizon: 60,
  rebalanceFrequency: 5,
  initialWeights: new Float64Array(0) as Weights,
  expectedReturns: [],
  covariances: [],
  riskAversion: 1.0,
  transactionCosts: DEFAULT_TRANSACTION_COSTS,
  terminalPenalty: 0.1,
  allowShort: false,
};
