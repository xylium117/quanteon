/**
 * Robust Portfolio Optimization Module
 * Main export for robust optimization beyond mean-variance
 */

// Core types
export type {
  // Ambiguity set types
  AmbiguitySetType,
  BaseAmbiguitySetConfig,
  BoxAmbiguitySetConfig,
  EllipsoidalAmbiguitySetConfig,
  WassersteinAmbiguitySetConfig,
  KLDivergenceAmbiguitySetConfig,
  FactorModelAmbiguitySetConfig,
  ScenarioAmbiguitySetConfig,
  CustomAmbiguitySetConfig,
  MomentAmbiguitySetConfig,
  AmbiguitySetConfig,
  AmbiguitySet,

  // Robust objective types
  RobustObjectiveType,
  RobustObjectiveConfig,
  RobustObjectiveFunction,

  // Robust problem types
  RobustOptimizationProblem,
  RobustSolver,
  RobustOptimizationSolution,

  // Regret types
  RegretType,
  RegretConfig,

  // Factory interfaces
  IAmbiguitySetFactory,
  IRobustObjectiveFactory,
} from "./robustTypes";

// Ambiguity sets
export {
  createBoxAmbiguitySet,
  createBoxAmbiguitySetFromData,
} from "./boxAmbiguitySet";

export {
  createEllipsoidalAmbiguitySet,
  createEllipsoidalAmbiguitySetFromData,
} from "./ellipsoidalAmbiguitySet";

export {
  createWassersteinAmbiguitySet,
  createWassersteinAmbiguitySetFromData,
} from "./wassersteinAmbiguitySet";

export {
  createKLDivergenceAmbiguitySet,
  createKLDivergenceAmbiguitySetFromData,
} from "./klDivergenceAmbiguitySet";

export {
  createFactorModelAmbiguitySet,
  createFactorModelAmbiguitySetFromData,
} from "./factorModelAmbiguitySet";

// Robust objectives
export {
  createBoxRobustMeanVarianceObjective,
  createEllipsoidalRobustMeanVarianceObjective,
  createWassersteinRobustMeanVarianceObjective,
  createWassersteinRobustCVaRObjective,
  createKLRobustMeanVarianceObjective,
  createKLRobustCVaRObjective,
} from "./robustObjectives";

// Robust solvers
export {
  RobustProjectedGradientSolver,
  RobustInteriorPointSolver,
  RobustFrankWolfeSolver,
  RobustSolverFactory,
} from "./robustSolvers";

// Factories (classes)
export { AmbiguitySetFactory, RobustObjectiveFactory } from "./robustFactory";

// Re-export base types for convenience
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
  SolverInfo,
  RiskModel,
  RiskModelConfig,
  ExpectedReturnsModel,
  ExpectedReturnsConfig,
  PortfolioMetrics,
  RiskDecomposition,
  EfficientFrontier,
  FrontierPoint,
} from "../types";
