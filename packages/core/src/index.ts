/**
 * @quanteon/core - Pure TypeScript Quantitative Finance Engine
 *
 * Core mathematical primitives, distributions, sampling, statistics, and engine.
 */

// Engine (greeks, adjoint AD, differentiable MC, exact sampling, rough volatility)
export * from "./engine";

// Sampling strategies (Monte Carlo, quasi-MC, adaptive, variance reduction)
export * from "./sampling";

// Statistics (accumulators, hypothesis testing, regression)
export * from "./statistics";

// Random number generation (Xoshiro256**, distributions, Box-Muller)
export * from "./random";

// Type definitions (simulation config, experiment model, random variables)
// Note: Some types are re-exported from their primary modules to avoid conflicts
export {
  // Random Variable & Distribution Types
  type DistributionType,
  type DistributionCategory,
  type DistributionParameter,
  type DistributionDefinition,
  type RandomVariable,
  type DeterministicParameter,
  type Expression,
  type OutputVariable,
  type Constraint,
  // Simulation Config & Results
  DEFAULT_SIMULATION_CONFIG,
  type SamplingMethod,
  type SimulationConfig,
  type SimulationResults,
  type OutputResults,
  type HistogramData,
  type ConvergenceData,
  type DescriptiveStatistics,
  type RiskMetrics,
  type TailRiskMetrics,
  type ScenarioResult,
  type SensitivityResult,
  // Experiment Model
  type ExperimentModel,
  // Experiment Comparison
  type ExperimentComparison,
  type ComparisonMetric,
  type DistributionOverlay,
  type StoredExperiment,
  // UI State Types
  type ViewMode,
  type PanelState,
  type ProgressCallbackData,
  type SimulationStatus,
  // Chart/Visualization Types
  type ChartConfig,
  type TooltipData,
  // Export Types
  type ExportFormat,
  type ExportOptions,
} from "./types";

// Probability distributions (continuous & discrete)
export * from "./distributions";

// Experiment management (comparison, examples, manager, store)
export * from "./experiments";

// Expression parsing and evaluation
export * from "./expression";

// Portfolio optimization (objectives, solvers, types, robust, graph, deep, MPC)
export * from "./portfolio/objectives";
export * from "./portfolio/solvers/base";
export * from "./portfolio/types";
export * from "./portfolio/robust";
export * from "./portfolio/graph";
export * from "./portfolio/deep";
export * from "./portfolio/mpc";
export {
  DEFAULT_RISK_PREMIA_CONFIG,
  DEFAULT_TRANSACTION_COSTS,
  RISK_PREMIA_STRATEGY_DEFAULTS,
  type RiskPremiaStrategy,
  type RiskPremiaConfig,
  type TransactionCostConfig,
  type RiskPremiaConstraints,
  type RiskPremiaResult,
  type FactorTimingSignal,
  type RiskPremiaBacktestResult,
  type RiskPremiaMetrics,
  type MultiFactorModel,
  type RiskPremiaOptimizerConfig,
} from "./portfolio/riskPremia/riskPremiaTypes";
export {
  getLoading,
  buildAssetCovarianceMatrix,
  computeFactorExposures,
  computeExpectedAssetReturns,
  decomposePortfolioRisk,
  estimateFactorModelFromReturns,
  standardizeFactorScores,
  type PortfolioRiskDecomposition,
} from "./portfolio/riskPremia/factorModelBuilder";
export {
  computeTransactionCost,
  RiskPremiaOptimizer,
} from "./portfolio/riskPremia/riskPremiaOptimizer";
export { runRiskPremiaBacktest } from "./portfolio/riskPremia/riskPremiaBacktester";

// Risk metrics (VaR, CVaR, tail risk, scenarios)
export * from "./risk";

// Sensitivity analysis (Sobol, Morris, correlation, tornado)
export * from "./sensitivity";

// SIMD / WASM SIMD Acceleration
export * from "./simd";

// Zero-Copy Memory Architecture
export * from "./memory";

// JIT Compilation
export * from "./jit";

// Distributed Execution Engine
export * from "./distributed";

// Profiling & Auto-Tuning
export * from "./profiling";

// Performance Telemetry Integration Demo
export * from "./telemetry";

// Simulation service (local TS engine)
export * from "./simulationService";

// Advanced Computational Methods (Rough Volatility, Signatures, Neural Operators, Quantum-Inspired, Causal Inference)
export * from "./advanced";

// Reference Baselines & Experimental Algorithms (Rust/TS parity)
export * from "./baselines";
export * from "./experimental";
