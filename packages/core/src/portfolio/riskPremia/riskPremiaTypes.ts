/**
 * Alternative Risk Premia Types
 * Types for factor investing and risk premia strategies
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  FactorModel,
  FactorLoadings,
  FactorCovariance,
  IdiosyncraticVariance,
} from "../types";

/** Re-export branded types for risk premia module */
export type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  FactorModel,
  FactorLoadings,
  FactorCovariance,
  IdiosyncraticVariance,
};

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
 * Risk premia configuration
 */
export interface RiskPremiaConfig {
  /** Strategy type */
  strategy: RiskPremiaStrategy;
  /** Factor model */
  factorModel: FactorModel;
  /** Target factor exposures */
  targetExposures: number[];
  /** Risk aversion */
  riskAversion: number;
  /** Transaction costs */
  transactionCosts: TransactionCostConfig;
  /** Constraints */
  constraints?: RiskPremiaConstraints;
  /** Rebalancing frequency */
  rebalanceFrequency: number;
  /** Lookback window for factor estimation */
  estimationWindow?: number;
  /** Custom parameters for custom strategy */
  customParams?: Record<string, number>;
}

/**
 * Transaction cost configuration
 */
export interface TransactionCostConfig {
  type:
    | "linear"
    | "quadratic"
    | "almgren-chriss"
    | "square-root"
    | "piecewise-linear"
    | "market-impact";
  linearCostBps?: number;
  quadraticCost?: number;
  almgrenChriss?: {
    permanentImpact: number;
    temporaryImpact: number;
    riskAversion: number;
    timeHorizon: number;
  };
  squareRoot?: {
    impactCoeff: number;
    dailyVolume: number;
    maxParticipationRate: number;
  };
  piecewiseLinear?: {
    breakpoints: number[];
    rates: number[];
  };
  marketImpact?: {
    volatility: number;
    adv: number;
    spreadBps: number;
  };
}

/**
 * Risk premia constraints
 */
export interface RiskPremiaConstraints {
  /** Maximum weight per asset */
  maxWeight?: number;
  /** Minimum weight per asset */
  minWeight?: number;
  /** Maximum leverage */
  maxLeverage?: number;
  /** Maximum turnover */
  maxTurnover?: number;
  /** Long-only constraint */
  longOnly?: boolean;
  /** Factor exposure limits [nFactors x 2] */
  factorExposureLimits?: number[][];
  /** Sector/industry constraints */
  sectorConstraints?: {
    sectorMap: Map<string, string>;
    maxSectorWeight: number;
  };
  /** ESG constraints */
  esgConstraints?: {
    minEsgScore: number;
    excludedAssets: string[];
  };
}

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
  /** Alpha (excess return over benchmark) */
  alpha?: number;
  /** Information ratio */
  informationRatio?: number;
}

/**
 * Factor timing signal
 */
export interface FactorTimingSignal {
  /** Factor name */
  factor: string;
  /** Expected factor return */
  expectedReturn: number;
  /** Signal strength (-1 to 1) */
  signalStrength: number;
  /** Confidence level */
  confidence: number;
  /** Signal type */
  type: "momentum" | "value" | "carry" | "macro" | "sentiment" | "custom";
}

/**
 * Risk premia backtest result
 */
export interface RiskPremiaBacktestResult {
  /** Rebalancing dates */
  rebalanceDates: number[];
  /** Weights at each rebalance [nRebalances x nAssets] */
  rebalanceWeights: Weights[];
  /** Portfolio returns between rebalances */
  periodReturns: number[];
  /** Benchmark returns */
  benchmarkReturns?: number[];
  /** Transaction costs */
  rebalanceCosts: number[];
  /** Turnover */
  rebalanceTurnover: number[];
  /** Factor exposures over time [nRebalances x nFactors] */
  factorExposuresHistory: number[][];
  /** Cumulative wealth */
  cumulativeWealth: number[];
  /** Performance metrics */
  metrics: RiskPremiaMetrics;
}

/**
 * Performance metrics for risk premia
 */
export interface RiskPremiaMetrics {
  /** Annualized return */
  annualizedReturn: number;
  /** Annualized volatility */
  annualizedVolatility: number;
  /** Sharpe ratio */
  sharpeRatio: number;
  /** Information ratio vs benchmark */
  informationRatio?: number;
  /** Maximum drawdown */
  maxDrawdown: number;
  /** Calmar ratio */
  calmarRatio: number;
  /** Total transaction costs */
  totalTransactionCosts: number;
  /** Total turnover */
  totalTurnover: number;
  /** Hit rate */
  hitRate: number;
  /** Factor timing accuracy */
  factorTimingAccuracy?: number;
  /** Alpha */
  alpha?: number;
  /** Beta to market */
  beta?: number;
}

/**
 * Multi-factor model specification
 */
export interface MultiFactorModel {
  /** Factor models */
  factors: FactorModel[];
  /** Factor correlation matrix */
  factorCorrelation: CovarianceMatrix;
  /** Factor risk premia (expected returns) */
  factorRiskPremia: ExpectedReturns;
  /** Asset loadings on each factor [nAssets x nFactors] */
  loadings: number[][];
}

/**
 * Risk premia optimizer configuration
 */
export interface RiskPremiaOptimizerConfig {
  /** Risk aversion */
  riskAversion: number;
  /** Transaction cost config */
  transactionCosts: TransactionCostConfig;
  /** Constraints */
  constraints?: RiskPremiaConstraints;
  /** Solver options */
  solverOptions?: {
    type: "qp" | "grad" | "admm";
    maxIterations?: number;
    tolerance?: number;
  };
}

/**
 * Default configurations
 */
export const DEFAULT_RISK_PREMIA_CONFIG: RiskPremiaConfig = {
  strategy: "multi-factor",
  factorModel: {
    factorNames: [],
    loadings: new Float64Array(0) as FactorLoadings,
    factorCovariance: new Float64Array(0) as FactorCovariance,
    idiosyncraticVariance: new Float64Array(0) as IdiosyncraticVariance,
    factorReturns: new Float64Array(0) as ExpectedReturns,
    numFactors: 0,
    numAssets: 0,
  },
  targetExposures: [],
  riskAversion: 1.0,
  transactionCosts: {
    type: "linear",
    linearCostBps: 10,
  },
  rebalanceFrequency: 20,
  estimationWindow: 252,
};

export const DEFAULT_TRANSACTION_COSTS: TransactionCostConfig = {
  type: "linear",
  linearCostBps: 10,
};

export const RISK_PREMIA_STRATEGY_DEFAULTS: Record<
  RiskPremiaStrategy,
  Partial<RiskPremiaConfig>
> = {
  "factor-tilt": {
    strategy: "factor-tilt",
    targetExposures: [0.5, 0.3, 0.2], // Example: value, momentum, quality
  },
  "risk-parity": {
    strategy: "risk-parity",
    targetExposures: [],
  },
  "minimum-variance": {
    strategy: "minimum-variance",
    targetExposures: [],
  },
  "maximum-diversification": {
    strategy: "maximum-diversification",
    targetExposures: [],
  },
  "equal-risk-contribution": {
    strategy: "equal-risk-contribution",
    targetExposures: [],
  },
  "factor-momentum": {
    strategy: "factor-momentum",
    targetExposures: [1.0, 0.0, 0.0], // Pure momentum
  },
  "factor-value": {
    strategy: "factor-value",
    targetExposures: [1.0, 0.0, 0.0], // Pure value
  },
  "factor-carry": {
    strategy: "factor-carry",
    targetExposures: [1.0, 0.0, 0.0], // Pure carry
  },
  "factor-quality": {
    strategy: "factor-quality",
    targetExposures: [1.0, 0.0, 0.0], // Pure quality
  },
  "factor-low-vol": {
    strategy: "factor-low-vol",
    targetExposures: [1.0, 0.0, 0.0], // Pure low vol
  },
  "multi-factor": {
    strategy: "multi-factor",
    targetExposures: [0.3, 0.3, 0.2, 0.1, 0.1], // Value, momentum, quality, low-vol, carry
  },
  custom: {
    strategy: "custom",
    targetExposures: [],
  },
};
