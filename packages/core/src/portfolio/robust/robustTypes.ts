/**
 * Robust Portfolio Optimization Types
 * Core type definitions for robust optimization beyond mean-variance
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  ObjectiveFunction,
  Constraint,
  ConstraintSet,
  OptimizationProblem,
  SolverConfig,
  SolverStatus,
  OptimizationSolution,
} from "../types";

// Re-export base types from main portfolio types
export type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  ObjectiveFunction,
  Constraint,
  ConstraintSet,
  OptimizationProblem,
  SolverConfig,
  SolverStatus,
  OptimizationSolution,
} from "../types";

// ============================================================================
// Ambiguity Set Types
// ============================================================================

/** Types of ambiguity sets for robust optimization */
export type AmbiguitySetType =
  | "box" // Box uncertainty: μ ∈ [μ̂ - δ, μ̂ + δ], Σ ∈ [Σ̂ - Δ, Σ̂ + Δ]
  | "ellipsoidal" // Ellipsoidal uncertainty: (μ - μ̂)'Ω⁻¹(μ - μ̂) ≤ ρ²
  | "wasserstein" // Wasserstein ball around empirical distribution
  | "kl-divergence" // KL-divergence ball
  | "moment" // Moment-based ambiguity (mean/covariance bounds)
  | "factor-model" // Factor model parameter uncertainty
  | "scenario" // Discrete scenario set
  | "custom";

/** Base ambiguity set configuration */
export interface BaseAmbiguitySetConfig {
  type: AmbiguitySetType;
  /** Confidence level (e.g., 0.95 for 95% confidence) */
  confidenceLevel: number;
  /** Whether set is data-driven (estimated from data) or user-specified */
  dataDriven: boolean;
}

/** Box uncertainty set: independent bounds on parameters */
export interface BoxAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "box";
  /** Mean return bounds: [lower, upper] per asset */
  meanBounds?: [Float64Array, Float64Array];
  /** Covariance bounds: multiplicative factor on diagonal */
  covMultiplier?: number;
  /** Correlation bounds: [-1+ε, 1-ε] */
  correlationBounds?: [number, number];
}

/** Ellipsoidal uncertainty set: (θ - θ̂)'Ω⁻¹(θ - θ̂) ≤ ρ² */
export interface EllipsoidalAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "ellipsoidal";
  /** Shape matrix for mean uncertainty */
  meanShapeMatrix?: CovarianceMatrix;
  /** Radius for mean uncertainty */
  meanRadius: number;
  /** Shape matrix for covariance uncertainty */
  covShapeMatrix?: CovarianceMatrix;
  /** Radius for covariance uncertainty */
  covRadius?: number;
}

/** Wasserstein ambiguity set: ball around empirical distribution */
export interface WassersteinAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "wasserstein";
  /** Wasserstein radius (ε) */
  radius: number;
  /** Order of Wasserstein distance (1 or 2) */
  order: 1 | 2;
  /** Reference distribution scenarios (if data-driven) */
  referenceScenarios?: Float64Array; // (numScenarios × numAssets)
  /** Support constraints for scenarios */
  support?: { lower: Float64Array; upper: Float64Array };
}

/** KL-divergence ambiguity set */
export interface KLDivergenceAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "kl-divergence";
  /** KL radius (η) */
  radius: number;
  /** Reference distribution parameters */
  referenceMean?: ExpectedReturns;
  referenceCovariance?: CovarianceMatrix;
}

/** Moment-based ambiguity set */
export interface MomentAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "moment";
  /** Mean bounds: E[μ] ∈ [μ_min, μ_max] */
  meanBounds?: [ExpectedReturns, ExpectedReturns];
  /** Covariance bounds: E[Σ] ⪯ Σ_max (Loewner order) */
  maxCovariance?: CovarianceMatrix;
  /** Minimum eigenvalue constraint */
  minEigenvalue?: number;
}

/** Factor model ambiguity set */
export interface FactorModelAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "factor-model";
  /** Nominal factor loadings (assets × factors) */
  nominalLoadings: Float64Array;
  /** Factor loading uncertainty radius */
  loadingsRadius: number;
  /** Nominal factor covariance */
  nominalFactorCov: Float64Array;
  /** Factor covariance uncertainty radius */
  factorCovRadius: number;
  /** Idiosyncratic variance bounds */
  idioVarBounds?: [Float64Array, Float64Array];
}

/** Scenario-based ambiguity set */
export interface ScenarioAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "scenario";
  /** Scenarios matrix (numScenarios × numAssets) */
  scenarios: Float64Array;
  /** Scenario probabilities (can be uncertain) */
  probabilities?: Float64Array;
  /** Probability ambiguity radius */
  probRadius?: number;
}

/** Custom ambiguity set with user-defined support function */
export interface CustomAmbiguitySetConfig extends BaseAmbiguitySetConfig {
  type: "custom";
  /** Support function: sup_{θ∈U} θ'x */
  supportFunction: (x: Float64Array) => number;
  /** Gradient of support function (for optimization) */
  supportGradient?: (x: Float64Array) => Float64Array;
}

/** Union of all ambiguity set configurations */
export type AmbiguitySetConfig =
  | BoxAmbiguitySetConfig
  | EllipsoidalAmbiguitySetConfig
  | WassersteinAmbiguitySetConfig
  | KLDivergenceAmbiguitySetConfig
  | MomentAmbiguitySetConfig
  | FactorModelAmbiguitySetConfig
  | ScenarioAmbiguitySetConfig
  | CustomAmbiguitySetConfig;

/** Ambiguity set trait for optimization */
export interface AmbiguitySet {
  readonly id: string;
  readonly name: string;
  readonly config: AmbiguitySetConfig;
  readonly numAssets: number;

  /**
   * Worst-case expectation of linear function c'θ over ambiguity set
   * sup_{θ∈U} c'θ
   */
  worstCaseLinear(c: Float64Array): number;

  /**
   * Worst-case expectation of quadratic function θ'Qθ + c'θ over ambiguity set
   * sup_{θ∈U} θ'Qθ + c'θ
   */
  worstCaseQuadratic(Q: Float64Array, c: Float64Array): number;

  /**
   * Worst-case portfolio variance: sup_{Σ∈U} w'Σw
   */
  worstCaseVariance(weights: Weights): number;

  /**
   * Worst-case portfolio return: inf_{μ∈U} w'μ
   */
  worstCaseReturn(weights: Weights): number;

  /**
   * Check if a parameter point is in the ambiguity set
   */
  contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean;

  /**
   * Get the nominal (center) parameters
   */
  getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix };
}

// ============================================================================
// Robust Objective Types
// ============================================================================

/** Robust objective types */
export type RobustObjectiveType =
  | "worst-case-mean-variance" // min_μ max_Σ w'Σw - λ w'μ
  | "worst-case-cvar" // Worst-case CVaR
  | "distributionally-robust" // sup_{P∈U} E_P[loss]
  | "robust-risk-parity" // Risk parity under worst-case
  | "robust-max-sharpe" // Worst-case Sharpe ratio
  | "minimax-regret" // Minimize maximum regret
  | "robust-max-diversification" // Worst-case diversification ratio
  | "custom";

/** Configuration for robust objectives */
export interface RobustObjectiveConfig {
  type: RobustObjectiveType;
  /** Ambiguity set for uncertainty */
  ambiguitySet: AmbiguitySet;
  /** Risk aversion parameter */
  riskAversion?: number;
  /** For minimax regret: reference portfolio */
  referenceWeights?: Weights;
  /** For CVaR: confidence level */
  confidenceLevel?: number;
  /** Custom parameters */
  customParams?: Record<string, unknown>;
}

/** Robust objective function trait */
export interface RobustObjectiveFunction {
  readonly id: string;
  readonly name: string;
  readonly type: RobustObjectiveType;
  readonly config: RobustObjectiveConfig;

  /**
   * Evaluate robust objective at given weights
   * Returns worst-case objective value
   */
  evaluate(weights: Weights): number;

  /**
   * Gradient of robust objective (if differentiable)
   */
  gradient?(weights: Weights): Float64Array;

  /**
   * Check if objective is convex in weights
   */
  isConvex(): boolean;

  readonly direction: "maximize" | "minimize";

  /**
   * Get the worst-case parameters at current weights
   */
  getWorstCaseParams(weights: Weights): {
    mean: ExpectedReturns;
    covariance: CovarianceMatrix;
  };
}

// ============================================================================
// Robust Optimization Problem
// ============================================================================

/** Robust optimization problem definition */
export interface RobustOptimizationProblem {
  readonly id: string;
  readonly name: string;
  readonly numAssets: number;
  readonly objective: RobustObjectiveFunction;
  readonly constraints: Constraint[];
  readonly ambiguitySet: AmbiguitySet;
  readonly assetIds: readonly string[];
  readonly metadata?: Record<string, unknown>;
}

/** Robust solver trait */
export interface RobustSolver {
  readonly id: string;
  readonly name: string;
  readonly supportedTypes: readonly RobustObjectiveType[];
  readonly supportedAmbiguitySets: readonly AmbiguitySetType[];

  /**
   * Solve the robust optimization problem
   */
  solve(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Promise<RobustOptimizationSolution>;

  canSolve(problem: RobustOptimizationProblem): boolean;
}

/** Robust optimization solution */
export interface RobustOptimizationSolution {
  readonly problemId: string;
  readonly weights: Weights;
  readonly nominalObjectiveValue: number;
  readonly worstCaseObjectiveValue: number;
  readonly worstCaseMean: ExpectedReturns;
  readonly worstCaseCovariance: CovarianceMatrix;
  readonly status: SolverStatus;
  readonly iterations: number;
  readonly solveTimeMs: number;
  readonly constraintViolations: Float64Array;
  readonly isOptimal: boolean;
  readonly diagnostics?: Record<string, unknown>;
}

// ============================================================================
// Regret Types
// ============================================================================

/** Regret calculation types */
export type RegretType =
  | "absolute" // max_θ [f(θ, w_ref) - f(θ, w)]
  | "relative" // max_θ [f(θ, w_ref) / f(θ, w) - 1]
  | "opportunity"; // max_θ [f(θ, w*) - f(θ, w)] where w* is optimal for θ

/** Regret objective configuration */
export interface RegretConfig {
  type: RegretType;
  /** Reference portfolio weights */
  referenceWeights: Weights;
  /** Ambiguity set for parameter uncertainty */
  ambiguitySet: AmbiguitySet;
  /** Base objective for regret calculation */
  baseObjective: RobustObjectiveFunction;
}

// ============================================================================
// Factory Types (interfaces for factory contracts)
// ============================================================================

/** Factory interface for creating ambiguity sets from data */
export interface IAmbiguitySetFactory {
  /** Create box ambiguity set from returns data */
  createBoxSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    confidenceLevel: number,
  ): BoxAmbiguitySetConfig;

  /** Create ellipsoidal ambiguity set from returns data */
  createEllipsoidalSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    confidenceLevel: number,
  ): EllipsoidalAmbiguitySetConfig;

  /** Create Wasserstein ambiguity set from scenarios */
  createWassersteinSet(
    scenarios: Float64Array,
    numAssets: number,
    numScenarios: number,
    radius: number,
    order: 1 | 2,
  ): WassersteinAmbiguitySetConfig;

  /** Create factor model ambiguity set */
  createFactorModelSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    numFactors: number,
    confidenceLevel: number,
  ): FactorModelAmbiguitySetConfig;

  /** Create scenario ambiguity set from historical data */
  createScenarioSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
  ): ScenarioAmbiguitySetConfig;
}

/** Factory interface for creating robust objectives */
export interface IRobustObjectiveFactory {
  /** Create worst-case mean-variance objective */
  createWorstCaseMeanVariance(
    ambiguitySet: AmbiguitySet,
    riskAversion: number,
  ): RobustObjectiveFunction;

  /** Create distributionally robust CVaR objective */
  createDistributionallyRobustCVaR(
    ambiguitySet: AmbiguitySet,
    confidenceLevel: number,
  ): RobustObjectiveFunction;

  /** Create robust risk parity objective */
  createRobustRiskParity(ambiguitySet: AmbiguitySet): RobustObjectiveFunction;

  /** Create minimax regret objective */
  createMinimaxRegret(config: RegretConfig): RobustObjectiveFunction;

  /** Create robust maximum Sharpe objective */
  createRobustMaxSharpe(
    ambiguitySet: AmbiguitySet,
    riskFreeRate: number,
  ): RobustObjectiveFunction;

  /** Create robust maximum diversification objective */
  createRobustMaxDiversification(
    ambiguitySet: AmbiguitySet,
  ): RobustObjectiveFunction;
}
