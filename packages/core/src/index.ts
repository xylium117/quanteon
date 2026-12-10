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
  type SamplingMethod,
  type SimulationConfig,
  type SimulationResults,
  type OutputResults,
  type HistogramData,
  type ConvergenceData,
  type DescriptiveStatistics,
  // Experiment Model
  type ExperimentModel,
  // Experiment Comparison
  type ExperimentComparison,
  type ComparisonMetric,
  type DistributionOverlay,
  type StoredExperiment,
  type ConfigurationComparison,
  type VariableComparison,
  type ParameterComparison,
  type ExpressionComparison,
  type OutputComparison,
  // UI State Types
  type TabId,
  type PanelLayout,
  type UIState,
} from "./types";

// Probability distributions (continuous & discrete)
export * from "./distributions";

// Experiment management (comparison, examples, manager, store)
export * from "./experiments";

// Expression parsing and evaluation
export * from "./expression";

// Portfolio optimization (objectives, solvers, types)
export * from "./portfolio";

// Risk metrics (VaR, CVaR, tail risk, scenarios)
export * from "./risk";

// Sensitivity analysis (Sobol, Morris, correlation, tornado)
export * from "./sensitivity";

// Utilities
export * from "./utils";

// SIMD / WASM SIMD Acceleration
export * from "./simd";

// WASM SIMD Kernels
export * from "@quanteon/wasm";

// Zero-Copy Memory Architecture
export * from "./memory";

// JIT Compilation
export * from "./jit";

// Web Workers (simulation worker)
export * from "./workers";

// Simulation service (local TS engine)
export * from "./simulationService";
