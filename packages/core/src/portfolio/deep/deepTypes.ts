/**
 * Deep Learning Portfolio Allocation Types
 * Types for neural network-based portfolio optimization
 */

import type { Weights, CovarianceMatrix, ExpectedReturns } from "../types";

/** Re-export branded types for deep learning module */
export type { Weights, CovarianceMatrix, ExpectedReturns };

/**
 * Neural network layer types
 */
export type LayerType =
  | "dense"
  | "dropout"
  | "batchnorm"
  | "activation"
  | "attention"
  | "lstm"
  | "gru";

/**
 * Activation functions
 */
export type ActivationType =
  | "relu"
  | "leaky-relu"
  | "elu"
  | "selu"
  | "tanh"
  | "sigmoid"
  | "softmax"
  | "softplus"
  | "swish"
  | "gelu"
  | "linear";

/**
 * Optimizer types
 */
export type OptimizerType =
  "sgd" | "adam" | "adamw" | "rmsprop" | "adagrad" | "adadelta";

/**
 * Loss function types
 */
export type LossType =
  | "mse"
  | "mae"
  | "huber"
  | "sharpe"
  | "sortino"
  | "max-drawdown"
  | "risk-parity"
  | "custom";

/**
 * Layer configuration
 */
export interface LayerConfig {
  type: LayerType;
  units?: number;
  activation?: ActivationType;
  dropoutRate?: number;
  inputDim?: number;
  returnSequences?: boolean;
  attentionHeads?: number;
  numHeads?: number; // Alias for attentionHeads
  useBias?: boolean;
}

/**
 * Neural network architecture configuration
 */
export interface NetworkArchitecture {
  layers: LayerConfig[];
  inputDim: number;
  outputDim: number;
}

/**
 * Training configuration
 */
export interface TrainingConfig {
  optimizer: OptimizerType;
  learningRate: number;
  loss: LossType;
  batchSize: number;
  epochs: number;
  validationSplit: number;
  earlyStoppingPatience?: number;
  earlyStoppingMinDelta?: number;
  learningRateSchedule?: {
    type: "constant" | "exponential" | "cosine" | "step";
    initialRate: number;
    decayRate?: number;
    decaySteps?: number;
  };
  gradientClipping?: number;
  weightDecay?: number;
}

/**
 * Deep learning allocation configuration
 */
export interface DeepAllocationConfig {
  architecture: NetworkArchitecture;
  training: TrainingConfig;
  features: "returns" | "covariance" | "both" | "custom";
  lookbackWindow: number;
  rebalanceFrequency: number;
  transactionCostModel?: {
    type: "linear" | "quadratic" | "fixed";
    costBps: number;
  };
  riskConstraints?: {
    maxWeight?: number;
    minWeight?: number;
    maxTurnover?: number;
    maxLeverage?: number;
  };
  ensembleSize?: number;
}

/**
 * Model state for saving/loading
 */
export interface ModelState {
  architecture: NetworkArchitecture;
  weights: Float64Array[];
  optimizerState: Record<string, Float64Array[]>;
  trainingHistory: TrainingHistory;
  normalization: {
    mean: Float64Array;
    std: Float64Array;
  };
}

/**
 * Training history
 */
export interface TrainingHistory {
  loss: number[];
  valLoss: number[];
  metrics: Record<string, number[]>;
  epoch: number;
}

/**
 * Feature set for deep learning models
 */
export interface FeatureSet {
  returns: Float64Array; // [lookback, nAssets]
  covariance: Float64Array; // [lookback, nAssets, nAssets] flattened
  timestamps?: number[];
  regimeLabels?: number[];
}

/**
 * Allocation result from deep learning model
 */
export interface DeepAllocationResult {
  weights: Weights;
  confidence: number;
  features: FeatureSet;
  modelState: ModelState;
  attribution: {
    featureImportance: Float64Array;
    shapValues?: Float64Array;
  };
  riskMetrics: {
    predictedReturn: number;
    predictedRisk: number;
    predictedSharpe: number;
    maxDrawdown: number;
  };
}

/**
 * Ensemble prediction result
 */
export interface EnsembleResult {
  weights: Weights;
  individualPredictions: Weights[];
  meanPrediction: Weights;
  stdPrediction: Weights;
  confidenceIntervals: {
    lower: Weights;
    upper: Weights;
  };
}

/**
 * Default configurations
 */
export const DEFAULT_NETWORK_ARCHITECTURE: NetworkArchitecture = {
  inputDim: 100,
  outputDim: 10,
  layers: [
    { type: "dense", units: 128, activation: "relu", dropoutRate: 0.2 },
    { type: "dense", units: 64, activation: "relu", dropoutRate: 0.2 },
    { type: "dense", units: 32, activation: "relu" },
    { type: "dense", units: 10, activation: "softmax" },
  ],
};

export const DEFAULT_TRAINING_CONFIG: TrainingConfig = {
  optimizer: "adam",
  learningRate: 1e-3,
  loss: "sharpe",
  batchSize: 32,
  epochs: 100,
  validationSplit: 0.2,
  earlyStoppingPatience: 10,
  earlyStoppingMinDelta: 1e-4,
  learningRateSchedule: {
    type: "cosine",
    initialRate: 1e-3,
  },
  gradientClipping: 1.0,
  weightDecay: 1e-5,
};

export const DEFAULT_DEEP_CONFIG: DeepAllocationConfig = {
  architecture: DEFAULT_NETWORK_ARCHITECTURE,
  training: DEFAULT_TRAINING_CONFIG,
  features: "both",
  lookbackWindow: 60,
  rebalanceFrequency: 20,
  transactionCostModel: {
    type: "linear",
    costBps: 10,
  },
  riskConstraints: {
    maxWeight: 0.3,
    minWeight: 0.0,
    maxTurnover: 0.5,
    maxLeverage: 1.0,
  },
  ensembleSize: 5,
};
