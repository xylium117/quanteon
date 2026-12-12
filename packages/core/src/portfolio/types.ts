/**
 * Portfolio Optimization Types
 * Core type definitions for the portfolio optimization framework
 */

import type { DistributionType } from "../types";

// ============================================================================
// Core Portfolio Types
// ============================================================================

/** Brand symbols for nominal typing */
export const __covarianceBrand = Symbol("covariance");
export const __expectedReturnsBrand = Symbol("expectedReturns");
export const __weightsBrand = Symbol("weights");
export const __factorLoadingsBrand = Symbol("factorLoadings");
export const __factorCovarianceBrand = Symbol("factorCovariance");
export const __assetCountBrand = Symbol("assetCount");

/** Portfolio weights vector (sum = 1 for fully invested) */
export type Weights = Float64Array & {
  readonly __brand: typeof __weightsBrand;
};

/** Asset identifiers */
export type AssetId = string;

/** Number of assets in portfolio */
export type AssetCount = number & {
  readonly __brand: typeof __assetCountBrand;
};

/** Expected returns vector */
export type ExpectedReturns = Float64Array & {
  readonly __brand: typeof __expectedReturnsBrand;
};

/** Covariance matrix (dense, row-major) */
export type CovarianceMatrix = Float64Array & {
  readonly __brand: typeof __covarianceBrand;
};

/** Factor loadings matrix: assets × factors */
export type FactorLoadings = Float64Array & {
  readonly __brand: typeof __factorLoadingsBrand;
};

/** Factor covariance matrix: factors × factors */
export type FactorCovariance = Float64Array & {
  readonly __brand: unique symbol;
};

/** Idiosyncratic variance vector (diagonal of D) */
export type IdiosyncraticVariance = Float64Array;

// ============================================================================
// Objective Function Types
// ============================================================================

/** Objective function types supported */
export type ObjectiveType =
  | "mean-variance"
  | "cvar"
  | "risk-parity"
  | "max-diversification"
  | "entropy"
  | "max-sharpe"
  | "min-variance"
  | "max-return"
  | "custom";

/** Configuration for objective functions */
export interface ObjectiveConfig {
  type: ObjectiveType;
  /** Risk aversion parameter (λ) for mean-variance */
  riskAversion?: number;
  /** Target return for max-sharpe / min-variance */
  targetReturn?: number;
  /** Target risk for max-return */
  targetRisk?: number;
  /** Confidence level for CVaR (e.g., 0.95) */
  confidenceLevel?: number;
  /** Custom objective parameters */
  customParams?: Record<string, number>;
}

/** Objective function trait - evaluates portfolio quality */
export interface ObjectiveFunction {
  /** Unique identifier for this objective */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;
  /** Objective type */
  readonly type: ObjectiveType;
  /** Configuration */
  readonly config: ObjectiveConfig;

  /**
   * Evaluate objective at given weights
   * @param weights Portfolio weights
   * @param expectedReturns Expected returns vector
   * @param covariance Covariance matrix
   * @returns Objective value (higher = better for maximization)
   */
  evaluate(
    weights: Weights,
    expectedReturns: ExpectedReturns,
    covariance: CovarianceMatrix,
  ): number;

  /**
   * Gradient of objective w.r.t. weights
   * @param weights Portfolio weights
   * @param expectedReturns Expected returns vector
   * @param covariance Covariance matrix
   * @returns Gradient vector
   */
  gradient(
    weights: Weights,
    expectedReturns: ExpectedReturns,
    covariance: CovarianceMatrix,
  ): Float64Array;

  /**
   * Hessian of objective w.r.t. weights (for second-order methods)
   * @param weights Portfolio weights
   * @param expectedReturns Expected returns vector
   * @param covariance Covariance matrix
   * @returns Hessian matrix (row-major)
   */
  hessian?(
    weights: Weights,
    expectedReturns: ExpectedReturns,
    covariance: CovarianceMatrix,
  ): Float64Array;

  /**
   * Check if objective is convex (for solver selection)
   */
  isConvex(): boolean;

  /**
   * Get objective direction
   */
  readonly direction: "maximize" | "minimize";
}

// ============================================================================
// Constraint Types
// ============================================================================

/** Constraint types */
export type ConstraintType =
  | "linear-equality"
  | "linear-inequality"
  | "box"
  | "cardinality"
  | "turnover"
  | "sector"
  | "factor-exposure"
  | "transaction-cost"
  | "group"
  | "custom";

/** Base constraint interface */
export interface BaseConstraint {
  /** Unique identifier */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;
  /** Constraint type */
  readonly type: ConstraintType;
  /** Whether constraint is active */
  readonly enabled: boolean;
}

/** Linear equality constraint: A * w = b */
export interface LinearEqualityConstraint extends BaseConstraint {
  type: "linear-equality";
  /** Constraint matrix (rows × assets) */
  readonly A: Float64Array;
  /** RHS vector */
  readonly b: Float64Array;
  /** Number of constraints (rows in A) */
  readonly numConstraints: number;
}

/** Linear inequality constraint: A * w ≤ b (or ≥) */
export interface LinearInequalityConstraint extends BaseConstraint {
  type: "linear-inequality";
  /** Constraint matrix (rows × assets) */
  readonly A: Float64Array;
  /** RHS vector */
  readonly b: Float64Array;
  /** Direction: '<=' or '>=' */
  readonly direction: "<=" | ">=";
  /** Number of constraints (rows in A) */
  readonly numConstraints: number;
}

/** Box constraints: lower ≤ w ≤ upper */
export interface BoxConstraint extends BaseConstraint {
  type: "box";
  /** Lower bounds per asset */
  readonly lower: Float64Array;
  /** Upper bounds per asset */
  readonly upper: Float64Array;
}

/** Cardinality constraint: limit number of non-zero positions */
export interface CardinalityConstraint extends BaseConstraint {
  type: "cardinality";
  /** Maximum number of non-zero weights */
  readonly maxNonZero: number;
  /** Minimum weight for "non-zero" (to avoid numerical issues) */
  readonly minWeightThreshold?: number;
}

/** Turnover constraint: limit portfolio turnover from current weights */
export interface TurnoverConstraint extends BaseConstraint {
  type: "turnover";
  /** Current portfolio weights */
  readonly currentWeights: Weights;
  /** Maximum allowed turnover (sum of absolute weight changes) */
  readonly maxTurnover: number;
  /** Whether to use one-way turnover (only buys or only sells) */
  readonly oneWay?: boolean;
}

/** Sector constraint: limit exposure to sectors */
export interface SectorConstraint extends BaseConstraint {
  type: "sector";
  /** Sector mapping: asset index -> sector id */
  readonly sectorMap: Map<number, string>;
  /** Maximum weight per sector */
  readonly maxSectorWeight: Map<string, number>;
  /** Minimum weight per sector (optional) */
  readonly minSectorWeight?: Map<string, number>;
}

/** Factor exposure constraint: limit factor betas */
export interface FactorExposureConstraint extends BaseConstraint {
  type: "factor-exposure";
  /** Factor loadings matrix (assets × factors) */
  readonly factorLoadings: FactorLoadings;
  /** Target factor exposures (betas) */
  readonly targetExposures: Float64Array;
  /** Tolerance around target */
  readonly tolerance: number;
  /** Whether to constrain absolute or relative exposure */
  readonly absolute: boolean;
}

/** Transaction cost constraint/model */
export interface TransactionCostConstraint extends BaseConstraint {
  type: "transaction-cost";
  /** Current weights */
  readonly currentWeights: Weights;
  /** Linear cost coefficient (per unit traded) */
  readonly linearCost: Float64Array;
  /** Quadratic cost coefficient (market impact) */
  readonly quadraticCost?: Float64Array;
  /** Maximum total transaction cost */
  readonly maxCost: number;
}

/** Group constraint: limit exposure to asset groups */
export interface GroupConstraint extends BaseConstraint {
  type: "group";
  /** Group membership: asset index -> group id */
  readonly groupMap: Map<number, string>;
  /** Maximum weight per group */
  readonly maxGroupWeight: Map<string, number>;
  /** Minimum weight per group (optional) */
  readonly minGroupWeight?: Map<string, number>;
}

/** Custom constraint with user-defined evaluation */
export interface CustomConstraint extends BaseConstraint {
  type: "custom";
  /** Custom evaluation function: returns constraint violation (≤ 0 = satisfied) */
  readonly evaluate: (weights: Weights) => Float64Array;
  /** Custom gradient function */
  readonly gradient?: (weights: Weights) => Float64Array;
  /** Number of constraint outputs */
  readonly numOutputs: number;
}

/** Union of all constraint types */
export type Constraint =
  | LinearEqualityConstraint
  | LinearInequalityConstraint
  | BoxConstraint
  | CardinalityConstraint
  | TurnoverConstraint
  | SectorConstraint
  | FactorExposureConstraint
  | TransactionCostConstraint
  | GroupConstraint
  | CustomConstraint;

/** Constraint set with metadata */
export interface ConstraintSet {
  /** All constraints */
  readonly constraints: readonly Constraint[];
  /** Linear equality constraints (extracted for solver efficiency) */
  readonly equalities: readonly LinearEqualityConstraint[];
  /** Linear inequality constraints */
  readonly inequalities: readonly LinearInequalityConstraint[];
  /** Box constraints */
  readonly boxes: readonly BoxConstraint[];
  /** Non-linear constraints */
  readonly nonlinear: readonly Constraint[];
}

// ============================================================================
// Risk Model Types
// ============================================================================

/** Covariance matrix representation types */
export type CovarianceType =
  "dense" | "factor" | "shrinkage" | "ledoit-wolf" | "oracle-approximating";

/** Risk model configuration */
export interface RiskModelConfig {
  type: CovarianceType;
  /** For factor models: number of factors */
  numFactors?: number;
  /** For shrinkage: shrinkage intensity (0-1) */
  shrinkageIntensity?: number;
  /** For factor models: factor returns window */
  factorWindow?: number;
  /** Minimum eigenvalue for regularization */
  minEigenvalue?: number;
  /** Whether to use robust estimation */
  robust?: boolean;
}

/** Risk model trait for covariance estimation */
export interface RiskModel {
  /** Unique identifier */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;
  /** Model configuration */
  readonly config: RiskModelConfig;

  /**
   * Fit the risk model to historical returns
   * @param returns Matrix of returns (time × assets)
   * @returns Estimated covariance matrix
   */
  fit(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
  ): CovarianceMatrix;

  /**
   * Update model with new observations (online learning)
   * @param newReturns New returns data
   * @param decayFactor Exponential decay factor (0-1)
   */
  update?(newReturns: Float64Array, decayFactor: number): CovarianceMatrix;

  /**
   * Get factor loadings if using factor model
   */
  getFactorLoadings?(): FactorLoadings;

  /**
   * Get factor covariance if using factor model
   */
  getFactorCovariance?(): FactorCovariance;

  /**
   * Get idiosyncratic variance if using factor model
   */
  getIdiosyncraticVariance?(): IdiosyncraticVariance;

  /**
   * Get effective number of parameters (for model selection)
   */
  getEffectiveParameters(): number;
}

/** Expected returns estimation */
export interface ExpectedReturnsModel {
  /** Unique identifier */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;

  /**
   * Estimate expected returns
   * @param returns Historical returns (time × assets)
   * @param config Estimation configuration
   */
  estimate(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    config?: ExpectedReturnsConfig,
  ): ExpectedReturns;
}

/** Expected returns estimation configuration */
export interface ExpectedReturnsConfig {
  /** Estimation method */
  method:
    | "sample-mean"
    | "capm"
    | "factor-model"
    | "black-litterman"
    | "shrinkage"
    | "custom";
  /** For factor models: factor loadings */
  factorLoadings?: FactorLoadings;
  /** For factor models: factor expected returns */
  factorReturns?: ExpectedReturns;
  /** For Black-Litterman: prior covariance */
  priorCovariance?: CovarianceMatrix;
  /** For Black-Litterman: views matrix */
  views?: Float64Array;
  /** For Black-Litterman: view confidences */
  viewConfidences?: Float64Array;
  /** For Black-Litterman: risk aversion */
  riskAversion?: number;
  /** Shrinkage intensity */
  shrinkageIntensity?: number;
  /** Custom estimator function */
  customEstimator?: (
    returns: Float64Array,
    n: number,
    T: number,
  ) => ExpectedReturns;
}

// ============================================================================
// Optimization Problem & Solution Types
// ============================================================================

/** Optimization problem definition */
export interface OptimizationProblem {
  /** Unique problem identifier */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;
  /** Number of assets */
  readonly numAssets: number;
  /** Objective function */
  readonly objective: ObjectiveFunction;
  /** Constraints */
  readonly constraints: ConstraintSet;
  /** Expected returns */
  readonly expectedReturns: ExpectedReturns;
  /** Covariance matrix */
  readonly covariance: CovarianceMatrix;
  /** Asset identifiers */
  readonly assetIds: readonly AssetId[];
  /** Problem metadata */
  readonly metadata?: Record<string, unknown>;
}

/** Solver status */
export type SolverStatus =
  | "optimal"
  | "suboptimal"
  | "infeasible"
  | "unbounded"
  | "max-iterations"
  | "numerical-error"
  | "not-started"
  | "running";

/** Optimization solution */
export interface OptimizationSolution {
  /** Problem ID this solves */
  readonly problemId: string;
  /** Optimal weights */
  readonly weights: Weights;
  /** Objective value at optimum */
  readonly objectiveValue: number;
  /** Solver status */
  readonly status: SolverStatus;
  /** Number of iterations */
  readonly iterations: number;
  /** Solve time in milliseconds */
  readonly solveTimeMs: number;
  /** Constraint violations at solution (should be ≤ 0) */
  readonly constraintViolations: Float64Array;
  /** Lagrange multipliers for equality constraints */
  readonly lagrangeMultipliersEquality?: Float64Array;
  /** Lagrange multipliers for inequality constraints */
  readonly lagrangeMultipliersInequality?: Float64Array;
  /** Solver-specific diagnostics */
  readonly diagnostics?: Record<string, unknown>;
  /** Whether solution is optimal (within tolerance) */
  readonly isOptimal: boolean;
  /** Optimality gap (for non-convex problems) */
  readonly optimalityGap?: number;
}

/** Solver configuration */
export interface SolverConfig {
  /** Maximum iterations */
  maxIterations: number;
  /** Convergence tolerance */
  tolerance: number;
  /** Whether to use warm start */
  warmStart?: boolean;
  /** Initial weights for warm start */
  initialWeights?: Weights;
  /** Verbose output */
  verbose?: boolean;
  /** Solver-specific options */
  options?: Record<string, unknown>;
}

/** Solver trait */
export interface Solver {
  /** Unique identifier */
  readonly id: string;
  /** Human-readable name */
  readonly name: string;
  /** Supported problem types */
  readonly supportedObjectives: readonly ObjectiveType[];
  /** Supported constraint types */
  readonly supportedConstraints: readonly ConstraintType[];
  /** Whether solver handles non-convex problems */
  readonly handlesNonConvex: boolean;
  /** Whether solver provides certificates */
  readonly providesCertificates: boolean;

  /**
   * Solve the optimization problem
   * @param problem Optimization problem
   * @param config Solver configuration
   * @returns Optimization solution
   */
  solve(
    problem: OptimizationProblem,
    config: SolverConfig,
  ): Promise<OptimizationSolution>;

  /**
   * Check if solver can handle a problem
   */
  canSolve(problem: OptimizationProblem): boolean;

  /**
   * Get solver information
   */
  getInfo(): SolverInfo;
}

/** Solver information */
export interface SolverInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  supportedObjectives: readonly ObjectiveType[];
  supportedConstraints: readonly ConstraintType[];
  handlesNonConvex: boolean;
  providesCertificates: boolean;
  typicalComplexity: "low" | "medium" | "high";
  recommendedFor: string[];
}

// ============================================================================
// Portfolio Builder Types
// ============================================================================

/** Portfolio builder state */
export interface PortfolioBuilderState {
  numAssets: number;
  assetIds: AssetId[];
  objective: ObjectiveFunction | null;
  constraints: Constraint[];
  expectedReturns: ExpectedReturns | null;
  covariance: CovarianceMatrix | null;
  currentWeights: Weights | null;
  riskModel: RiskModel | null;
  expectedReturnsModel: ExpectedReturnsModel | null;
}

/** Fluent builder for portfolio optimization problems */
export interface PortfolioBuilder {
  /** Set number of assets and IDs */
  withAssets(assetIds: readonly AssetId[]): this;
  /** Set asset universe from returns data */
  withAssetUniverse(returns: Float64Array, assetIds: readonly AssetId[]): this;

  /** Set objective function */
  withObjective(objective: ObjectiveFunction): this;
  /** Mean-variance objective */
  meanVariance(riskAversion: number): this;
  /** CVaR objective */
  cvar(confidenceLevel: number): this;
  /** Risk parity objective */
  riskParity(): this;
  /** Maximum diversification objective */
  maxDiversification(): this;
  /** Entropy regularization objective */
  entropy(temperature: number): this;
  /** Maximum Sharpe ratio */
  maxSharpe(riskFreeRate?: number): this;
  /** Minimum variance */
  minVariance(targetReturn?: number): this;
  /** Maximum return */
  maxReturn(targetRisk?: number): this;
  /** Custom objective */
  customObjective(
    id: string,
    name: string,
    evaluate: ObjectiveFunction["evaluate"],
    gradient: ObjectiveFunction["gradient"],
    options?: Partial<ObjectiveConfig>,
  ): this;

  /** Add constraint */
  addConstraint(constraint: Constraint): this;
  /** Box constraints (long-only, leverage limits) */
  longOnly(): this;
  /** Weight bounds per asset */
  weightBounds(
    lower: number | Float64Array,
    upper: number | Float64Array,
  ): this;
  /** Leverage constraint (sum of absolute weights) */
  maxLeverage(leverage: number): this;
  /** Cardinality constraint */
  maxPositions(maxNonZero: number): this;
  /** Turnover constraint */
  maxTurnover(currentWeights: Weights, maxTurnover: number): this;
  /** Sector constraints */
  sectorLimits(
    sectorMap: Map<number, string>,
    maxSectorWeight: Map<string, number>,
    minSectorWeight?: Map<string, number>,
  ): this;
  /** Factor exposure constraints */
  factorExposure(
    factorLoadings: FactorLoadings,
    targetExposures: Float64Array,
    tolerance: number,
  ): this;
  /** Transaction cost constraints */
  transactionCosts(
    currentWeights: Weights,
    linearCost: Float64Array,
    maxCost: number,
    quadraticCost?: Float64Array,
  ): this;
  /** Group constraints */
  groupLimits(
    groupMap: Map<number, string>,
    maxGroupWeight: Map<string, number>,
    minGroupWeight?: Map<string, number>,
  ): this;
  /** Custom constraint */
  customConstraint(
    id: string,
    name: string,
    evaluate: (weights: Weights) => Float64Array,
    numOutputs: number,
    gradient?: (weights: Weights) => Float64Array,
  ): this;

  /** Set expected returns directly */
  withExpectedReturns(returns: ExpectedReturns): this;
  /** Estimate expected returns from data */
  estimateExpectedReturns(
    returns: Float64Array,
    config?: ExpectedReturnsConfig,
  ): this;
  /** Set covariance matrix directly */
  withCovariance(covariance: CovarianceMatrix): this;
  /** Estimate covariance from data */
  estimateCovariance(returns: Float64Array, config?: RiskModelConfig): this;
  /** Set risk model */
  withRiskModel(model: RiskModel): this;
  /** Set expected returns model */
  withExpectedReturnsModel(model: ExpectedReturnsModel): this;
  /** Set current portfolio for turnover/transaction costs */
  withCurrentWeights(weights: Weights): this;

  /** Build the optimization problem */
  build(): OptimizationProblem;
  /** Build and solve in one step */
  solve(
    solver: Solver,
    config?: Partial<SolverConfig>,
  ): Promise<OptimizationSolution>;
}

// ============================================================================
// Portfolio Analytics Types
// ============================================================================

/** Portfolio performance metrics */
export interface PortfolioMetrics {
  /** Expected return */
  expectedReturn: number;
  /** Expected volatility (standard deviation) */
  volatility: number;
  /** Sharpe ratio */
  sharpeRatio: number;
  /** Sortino ratio */
  sortinoRatio: number;
  /** CVaR at specified confidence level */
  cvar: number;
  /** VaR at specified confidence level */
  var: number;
  /** Maximum drawdown */
  maxDrawdown: number;
  /** Calmar ratio */
  calmarRatio: number;
  /** Portfolio variance */
  variance: number;
  /** Portfolio skewness */
  skewness: number;
  /** Portfolio kurtosis */
  kurtosis: number;
  /** Diversification ratio */
  diversificationRatio: number;
  /** Effective number of bets */
  effectiveBets: number;
  /** Concentration (Herfindahl index) */
  concentration: number;
  /** Turnover */
  turnover: number;
  /** Transaction costs */
  transactionCosts: number;
}

/** Portfolio risk decomposition */
export interface RiskDecomposition {
  /** Total portfolio variance */
  totalVariance: number;
  /** Factor contributions to variance */
  factorContributions: Float64Array;
  /** Idiosyncratic contributions to variance */
  idiosyncraticContributions: Float64Array;
  /** Marginal risk contributions */
  marginalRisk: Float64Array;
  /** Component risk contributions (weight * marginal) */
  componentRisk: Float64Array;
  /** Risk contribution percentages */
  riskContributionPct: Float64Array;
}

/** Efficient frontier point */
export interface FrontierPoint {
  /** Expected return */
  return: number;
  /** Volatility */
  risk: number;
  /** Portfolio weights */
  weights: Weights;
  /** Sharpe ratio */
  sharpeRatio: number;
}

/** Efficient frontier */
export interface EfficientFrontier {
  /** Points on the frontier */
  readonly points: readonly FrontierPoint[];
  /** Minimum variance portfolio */
  readonly minVariance: FrontierPoint;
  /** Maximum Sharpe portfolio (if risk-free rate provided) */
  readonly maxSharpe?: FrontierPoint;
  /** Risk-free rate used */
  readonly riskFreeRate?: number;
}

// ============================================================================
// Factor Model Types
// ============================================================================

/** Factor model specification */
export interface FactorModel {
  /** Factor names */
  readonly factorNames: readonly string[];
  /** Factor loadings (assets × factors) */
  readonly loadings: FactorLoadings;
  /** Factor covariance matrix (factors × factors) */
  readonly factorCovariance: FactorCovariance;
  /** Idiosyncratic variance (diagonal) */
  readonly idiosyncraticVariance: IdiosyncraticVariance;
  /** Factor expected returns */
  readonly factorReturns: ExpectedReturns;
  /** Number of factors */
  readonly numFactors: number;
  /** Number of assets */
  readonly numAssets: number;
}

/** Factor model estimation result */
export interface FactorModelResult {
  /** Estimated factor model */
  readonly model: FactorModel;
  /** Explained variance ratio per factor */
  readonly explainedVariance: Float64Array;
  /** Total explained variance */
  readonly totalExplainedVariance: number;
  /** Residuals (time × assets) */
  readonly residuals: Float64Array;
  /** R-squared per asset */
  readonly rSquared: Float64Array;
}

// ============================================================================
// Black-Litterman Types
// ============================================================================

/** Black-Litterman view */
export interface BLView {
  /** View portfolio weights (picker vector) */
  readonly portfolio: Weights;
  /** View expected return */
  readonly expectedReturn: number;
  /** View confidence (inverse of variance) */
  readonly confidence: number;
}

/** Black-Litterman configuration */
export interface BlackLittermanConfig {
  /** Prior covariance matrix */
  priorCovariance: CovarianceMatrix;
  /** Risk aversion parameter */
  riskAversion: number;
  /** Market equilibrium weights (market cap weights) */
  marketWeights: Weights;
  /** Views */
  views: readonly BLView[];
  /** View uncertainty scaling (tau) */
  tau?: number;
}

/** Black-Litterman result */
export interface BlackLittermanResult {
  /** Posterior expected returns */
  posteriorReturns: ExpectedReturns;
  /** Posterior covariance */
  posteriorCovariance: CovarianceMatrix;
  /** Implied equilibrium returns */
  impliedReturns: ExpectedReturns;
  /** View-implied returns */
  viewImpliedReturns: ExpectedReturns;
}

// ============================================================================
// Re-export core types for convenience
// ============================================================================

export type {
  DistributionType,
  // DistributionParameter,
  // DistributionDefinition,
} from "../types";
