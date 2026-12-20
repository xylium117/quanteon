/**
 * Core type definitions for QUANTEON
 */

// ============================================================================
// Random Variable & Distribution Types
// ============================================================================

export type DistributionType =
  | "uniform"
  | "normal"
  | "exponential"
  | "gamma"
  | "beta"
  | "weibull"
  | "lognormal"
  | "triangular"
  | "chi-square"
  | "student-t"
  | "f-distribution"
  | "cauchy"
  | "laplace"
  | "pareto"
  | "bernoulli"
  | "binomial"
  | "poisson"
  | "geometric"
  | "negative-binomial"
  | "hypergeometric"
  | "discrete-uniform"
  | "categorical";

export type DistributionCategory = "continuous" | "discrete";

export interface DistributionParameter {
  name: string;
  label: string;
  type: "number" | "integer" | "positive" | "probability" | "array";
  defaultValue: number | number[];
  min?: number;
  max?: number;
  step?: number;
  description: string;
  validator?: (value: number | number[]) => boolean;
}

export interface DistributionDefinition {
  type: DistributionType;
  name: string;
  category: DistributionCategory;
  description: string;
  parameters: DistributionParameter[];
  support: { min: number | "-inf"; max: number | "+inf" };
  pdf?: (x: number, params: Record<string, number>) => number;
  cdf?: (x: number, params: Record<string, number>) => number;
  quantile?: (p: number, params: Record<string, number>) => number;
  mean: (params: Record<string, number>) => number;
  variance: (params: Record<string, number>) => number;
  sample: (params: Record<string, number>, rng: () => number) => number;
  sampleBatch?: (params: Record<string, number>, n: number, rng: () => number) => Float64Array;
}

// ============================================================================
// Random Variable Configuration
// ============================================================================

export interface RandomVariable {
  id: string;
  name: string;
  symbol: string;
  distribution: DistributionType;
  parameters: Record<string, number>;
  description?: string;
}

export interface DeterministicParameter {
  id: string;
  name: string;
  symbol: string;
  value: number;
  description?: string;
}

// ============================================================================
// Simulation Configuration
// ============================================================================

export type SamplingMethod =
  | "monte-carlo"
  | "stratified"
  | "latin-hypercube"
  | "antithetic"
  | "importance"
  | "sobol"
  | "halton"
  | "faure"
  | "randomized-qmc"
  | "adaptive";

export interface SimulationConfig {
  iterations: number;
  seed: number | null;
  samplingMethod: SamplingMethod;
  confidenceLevel: number;
  batchSize: number;
  executionMode: "sync" | "async" | "worker";
}

export const DEFAULT_SIMULATION_CONFIG: SimulationConfig = {
  iterations: 10000,
  seed: null,
  samplingMethod: "monte-carlo",
  confidenceLevel: 0.95,
  batchSize: 1000,
  executionMode: "worker",
};

// ============================================================================
// Experiment Model
// ============================================================================

export interface ExperimentModel {
  id: string;
  name: string;
  description: string;
  variables: RandomVariable[];
  parameters: DeterministicParameter[];
  expressions: Expression[];
  outputVariables: OutputVariable[];
  constraints?: Constraint[];
  defaultSimulationConfig?: SimulationConfig;
  tags?: string[];
  createdAt: number;
  updatedAt: number;
  version: number;
}

export interface Expression {
  id: string;
  name: string;
  symbol: string;
  formula: string;
  dependencies: string[];
  description?: string;
}

export interface OutputVariable {
  id: string;
  name: string;
  symbol: string;
  expressionId: string;
  description?: string;
}

export interface Constraint {
  id: string;
  expression: string;
  type: "hard" | "soft";
  penalty?: number;
}

// ============================================================================
// Simulation Results
// ============================================================================

export interface SimulationResults {
  experimentId: string;
  config: SimulationConfig;
  iterationsCompleted: number;
  executionTimeMs: number;
  outputs: OutputResults[];
  metadata: {
    seed: number;
    samplingMethod: SamplingMethod;
    timestamp: number;
    version: string;
  };
}

export interface OutputResults {
  variableId: string;
  variableName: string;
  variableSymbol: string;
  samples: number[];
  statistics: DescriptiveStatistics;
  histogram: HistogramData;
  convergence: ConvergenceData;
}

export interface DescriptiveStatistics {
  count: number;
  mean: number;
  median: number;
  variance: number;
  standardDeviation: number;
  standardError: number;
  min: number;
  max: number;
  q1: number;
  q3: number;
  iqr: number;
  skewness: number;
  kurtosis: number;
  confidenceInterval: { lower: number; upper: number; level: number };
  percentiles: Record<number, number>;
}

export interface HistogramData {
  bins: number[];
  counts: number[];
  density: number[];
  binWidth: number;
  binEdges: number[];
}

export interface ConvergenceData {
  iteration: number[];
  runningMean: number[];
  runningStd: number[];
  confidenceLower: number[];
  confidenceUpper: number[];
  theoreticalMean?: number;
}

// ============================================================================
// Sampling Types
// ============================================================================

export interface SampleMatrix {
  data: Float64Array;
  rows: number;
  cols: number;
  variableNames: string[];
}

export interface SamplingStrategy {
  generate(n: number, dims: number, rng: () => number): Float64Array;
  name: SamplingMethod;
  description: string;
}

// ============================================================================
// Risk Analysis Types
// ============================================================================

export interface RiskMetrics {
  var: number; // Value at Risk
  cvar: number; // Conditional Value at Risk (Expected Shortfall)
  probabilityOfExceedance: number;
  exceedanceThreshold: number;
  tailRisk: TailRiskMetrics;
}

export interface TailRiskMetrics {
  quantile95: number;
  quantile99: number;
  quantile995: number;
  maxLoss: number;
  expectedShortfall95: number;
  expectedShortfall99: number;
}

export interface ScenarioResult {
  name: string;
  config: SimulationConfig;
  results: SimulationResults;
  riskMetrics: RiskMetrics;
}

// ============================================================================
// Sensitivity Analysis Types
// ============================================================================

export interface SensitivityResult {
  variableId: string;
  variableName: string;
  correlation: number;
  rankCorrelation: number;
  varianceContribution: number;
  sobolIndex?: number;
  tornadoData: TornadoPoint[];
}

export interface TornadoPoint {
  parameter: string;
  lowValue: number;
  highValue: number;
  baseValue: number;
  impact: number;
}

// ============================================================================
// Expression Evaluation Types
// ============================================================================

export interface ParsedExpression {
  ast: ExpressionNode;
  variables: Set<string>;
  constants: Set<string>;
}

export type ExpressionNode =
  | { type: "number"; value: number }
  | { type: "variable"; name: string }
  | {
      type: "binary";
      operator: BinaryOperator;
      left: ExpressionNode;
      right: ExpressionNode;
    }
  | { type: "unary"; operator: UnaryOperator; operand: ExpressionNode }
  | { type: "function"; name: string; args: ExpressionNode[] }
  | { type: "call"; name: string; args: ExpressionNode[] };

export type BinaryOperator = "+" | "-" | "*" | "/" | "^" | "%";
export type UnaryOperator = "-" | "+" | "!";

export interface EvaluationContext {
  variables: Record<string, number>;
  functions: Record<string, (...args: number[]) => number>;
  randomVariables: Record<string, () => number>;
}

// ============================================================================
// Experiment Storage
// ============================================================================

export interface StoredExperiment {
  id: string;
  model: ExperimentModel;
  results?: SimulationResults;
  tags: string[];
  isFavorite: boolean;
}

export interface ExperimentComparison {
  experimentIds: string[];
  metrics: ComparisonMetric[];
  distributionOverlays: DistributionOverlay[];
}

export interface ComparisonMetric {
  name: string;
  values: Record<string, number>;
}

export interface DistributionOverlay {
  experimentId: string;
  variableId: string;
  histogram: HistogramData;
  pdf?: number[];
}

// ============================================================================
// UI State Types
// ============================================================================

export type ViewMode =
  | "overview"
  | "studio"
  | "distributions"
  | "lab"
  | "risk"
  | "sensitivity"
  | "history"
  | "docs"
  | "settings"
  | "portfolio"
  | "backtest"
  | "data"
  | "research"
  | "compute";

export interface PanelState {
  leftCollapsed: boolean;
  rightCollapsed: boolean;
  centerWidth: number;
}

export interface ProgressCallbackData {
  progress: number;
  currentIteration: number;
  totalIterations: number;
  elapsedMs: number;
  estimatedRemainingMs: number;
}

export interface SimulationStatus {
  state: "idle" | "running" | "paused" | "completed" | "error" | "cancelled";
  progress: number;
  currentIteration: number;
  totalIterations: number;
  elapsedMs: number;
  estimatedRemainingMs: number;
  error?: string;
}

// ============================================================================
// Chart/Visualization Types
// ============================================================================

export interface ChartConfig {
  width?: number;
  height?: number;
  margin?: { top: number; right: number; bottom: number; left: number };
  showGrid?: boolean;
  showLegend?: boolean;
  theme?: "dark" | "light";
  animationDuration?: number;
}

export interface TooltipData {
  x: number;
  y: number;
  label: string;
  value: number;
  metadata?: Record<string, unknown>;
}

// ============================================================================
// Export Types
// ============================================================================

export type ExportFormat = "json" | "csv" | "html" | "markdown";

export interface ExportOptions {
  format: ExportFormat;
  includeResults: boolean;
  includeConfig: boolean;
  includeMetadata: boolean;
  precision: number;
}
