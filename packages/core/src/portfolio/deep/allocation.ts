/**
 * Deep Learning Portfolio Allocation
 * High-level interface for neural network-based portfolio optimization
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  DeepAllocationConfig,
  DeepAllocationResult,
  FeatureSet,
  EnsembleResult,
  ModelState,
  NetworkArchitecture,
} from "./deepTypes";
import { DEFAULT_DEEP_CONFIG } from "./deepTypes";
import {
  PortfolioModel,
  ModelEnsemble,
  createDefaultModel,
  createLSTMModel,
  createAttentionModel,
} from "./model";
import {
  buildFeatureSet,
  createSlidingWindows,
  createTargets,
  extractFeatures,
  computeNormalizationStats,
  normalizeFeatures,
  applyRiskConstraints,
} from "./features";
import { tensor } from "./tensor";
import {
  asWeights,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";

/**
 * Deep allocation result with full details
 */
export interface DeepAllocationOutput {
  weights: Weights;
  confidence: number;
  modelType: "feedforward" | "lstm" | "attention" | "ensemble";
  features: FeatureSet;
  normalization: { mean: Float64Array; std: Float64Array };
  riskMetrics: {
    predictedReturn: number;
    predictedRisk: number;
    predictedSharpe: number;
    maxDrawdown: number;
  };
  attribution: {
    featureImportance: Float64Array;
  };
  ensemble?: EnsembleResult;
}

/**
 * Train a deep learning portfolio model
 */
export async function trainDeepAllocationModel(
  returns: Float64Array,
  nAssets: number,
  config: Partial<DeepAllocationConfig> = {},
  modelType: "feedforward" | "lstm" | "attention" | "ensemble" = "feedforward",
): Promise<{
  model: PortfolioModel | ModelEnsemble;
  normalization: { mean: Float64Array; std: Float64Array };
}> {
  // Merge with default config
  const fullConfig: DeepAllocationConfig = {
    ...DEFAULT_DEEP_CONFIG,
    ...config,
    architecture: {
      ...DEFAULT_DEEP_CONFIG.architecture,
      ...config.architecture,
      inputDim:
        config.architecture?.inputDim ??
        nAssets *
          (config.lookbackWindow ?? DEFAULT_DEEP_CONFIG.lookbackWindow) *
          2,
      outputDim: config.architecture?.outputDim ?? nAssets,
    },
    training: {
      ...DEFAULT_DEEP_CONFIG.training,
      ...config.training,
    },
  };

  // Create sliding windows for training
  const featureSets = createSlidingWindows(
    returns,
    nAssets,
    fullConfig.lookbackWindow,
    1,
    5, // Step by 5 days
  );

  if (featureSets.length < 10) {
    throw new Error("Insufficient data for training");
  }

  // Create targets (mean-variance optimal weights)
  const targets = createTargets(featureSets, nAssets);

  // Extract features and compute normalization
  const rawFeatures = featureSets.map((fs) => extractFeatures(fs, fullConfig));
  const normalization = computeNormalizationStats(featureSets, fullConfig);

  // Normalize features
  const normalizedFeatures = rawFeatures.map((f) =>
    normalizeFeatures(f, normalization),
  );

  // Convert to tensors
  const inputDim = normalizedFeatures[0].length;
  const batchSize = Math.min(
    fullConfig.training.batchSize,
    normalizedFeatures.length,
  );

  // Create model(s)
  let model: PortfolioModel | ModelEnsemble;

  // Use the actual feature dimension for inputDim
  const actualInputDim = normalizedFeatures[0].length;
  const modelArchitecture: NetworkArchitecture = {
    ...fullConfig.architecture,
    inputDim: actualInputDim,
    outputDim: nAssets,
  };

  if (modelType === "ensemble") {
    const architectures = [
      modelArchitecture,
      {
        ...modelArchitecture,
        layers: [...modelArchitecture.layers].reverse(),
      },
      {
        ...modelArchitecture,
        layers: modelArchitecture.layers.map((l) => ({
          ...l,
          units: (l.units ?? 64) * 2,
        })),
      },
    ];
    model = new ModelEnsemble(architectures, fullConfig.training);
  } else if (modelType === "lstm") {
    // For LSTM with flattened features, use actualInputDim as inputDim
    // and treat the sequence as a single timestep (seqLen=1)
    const lstmArchitecture: NetworkArchitecture = {
      ...modelArchitecture,
      inputDim: actualInputDim,
      layers: [
        { type: "lstm", units: 128, returnSequences: false },
        { type: "dropout", dropoutRate: 0.2 },
        { type: "dense", units: 64, activation: "relu" },
        { type: "dropout", dropoutRate: 0.2 },
        { type: "dense", units: 32, activation: "relu" },
        { type: "dense", units: nAssets, activation: "softmax" },
      ],
    };
    model = new PortfolioModel(lstmArchitecture, fullConfig.training);
  } else if (modelType === "attention") {
    const attentionArchitecture: NetworkArchitecture = {
      ...modelArchitecture,
      layers: [
        { type: "dense", units: 256, activation: "relu", dropoutRate: 0.3 },
        { type: "batchnorm", units: 256 },
        { type: "attention", units: 128, attentionHeads: 4 },
        { type: "dense", units: 64, activation: "relu", dropoutRate: 0.2 },
        { type: "dense", units: nAssets, activation: "softmax" },
      ],
    };
    model = new PortfolioModel(attentionArchitecture, fullConfig.training);
  } else {
    // Feedforward model with config's layers or default
    const ffArchitecture: NetworkArchitecture = {
      ...modelArchitecture,
      layers:
        modelArchitecture.layers.length > 0
          ? modelArchitecture.layers
          : [
              {
                type: "dense",
                units: 256,
                activation: "relu",
                dropoutRate: 0.3,
              },
              { type: "batchnorm", units: 256 },
              {
                type: "dense",
                units: 128,
                activation: "relu",
                dropoutRate: 0.3,
              },
              { type: "batchnorm", units: 128 },
              {
                type: "dense",
                units: 64,
                activation: "relu",
                dropoutRate: 0.2,
              },
              { type: "dense", units: nAssets, activation: "softmax" },
            ],
    };
    model = new PortfolioModel(ffArchitecture, fullConfig.training);
  }

  // Training loop (simplified)
  const epochs = fullConfig.training.epochs;
  const patience = fullConfig.training.earlyStoppingPatience ?? 10;
  let bestLoss = Infinity;
  let patienceCounter = 0;

  for (let epoch = 0; epoch < epochs; epoch++) {
    // Shuffle data
    const indices = Array.from(
      { length: normalizedFeatures.length },
      (_, i) => i,
    );
    for (let i = indices.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [indices[i], indices[j]] = [indices[j], indices[i]];
    }

    let epochLoss = 0;
    let batchCount = 0;

    // Mini-batch training
    for (let i = 0; i < normalizedFeatures.length; i += batchSize) {
      const batchIndices = indices.slice(i, i + batchSize);
      const batchInputs = batchIndices.map((idx) => normalizedFeatures[idx]);
      const batchTargets = batchIndices.map((idx) => targets[idx]);

      // Convert to tensors (simplified - real implementation would batch properly)
      for (let b = 0; b < batchInputs.length; b++) {
        const inputTensor = tensor(batchInputs[b], [1, inputDim]);
        const targetTensor = tensor(batchTargets[b], [1, nAssets]);

        const loss =
          model instanceof PortfolioModel
            ? model.trainBatch(inputTensor, targetTensor)
            : model.train(inputTensor, targetTensor)[0];

        epochLoss += loss;
        batchCount++;
      }
    }

    const avgLoss = epochLoss / Math.max(batchCount, 1);

    // Early stopping
    if (
      avgLoss <
      bestLoss - (fullConfig.training.earlyStoppingMinDelta ?? 1e-4)
    ) {
      bestLoss = avgLoss;
      patienceCounter = 0;
    } else {
      patienceCounter++;
      if (patienceCounter >= patience) {
        break;
      }
    }
  }

  return { model, normalization };
}

/**
 * Generate portfolio allocation using trained model
 */
export function predictDeepAllocation(
  model: PortfolioModel | ModelEnsemble,
  returns: Float64Array,
  nAssets: number,
  normalization: { mean: Float64Array; std: Float64Array },
  config: DeepAllocationConfig,
  covariance?: CovarianceMatrix,
): DeepAllocationOutput {
  // Build feature set from recent data
  const featureSet = buildFeatureSet(
    returns,
    nAssets,
    config.lookbackWindow,
    covariance,
  );

  // Extract and normalize features
  const rawFeatures = extractFeatures(featureSet, config);
  const normalizedFeatures = normalizeFeatures(rawFeatures, normalization);

  // Predict
  let weights: Weights;
  let confidence: number;
  let ensembleResult: EnsembleResult | undefined;

  if (model instanceof ModelEnsemble) {
    const prediction = model.predict(normalizedFeatures);
    weights = applyRiskConstraints(prediction.mean, config.riskConstraints);
    confidence =
      1 /
      (1 +
        prediction.std.reduce((a: number, b: number) => a + b, 0) /
          prediction.std.length);
    ensembleResult = {
      weights,
      individualPredictions: prediction.individual,
      meanPrediction: prediction.mean,
      stdPrediction: prediction.std,
      confidenceIntervals: model.getConfidenceIntervals(normalizedFeatures),
    };
  } else {
    weights = model.predict(normalizedFeatures);
    weights = applyRiskConstraints(weights, config.riskConstraints);
    confidence = 0.8; // Placeholder
  }

  // Compute risk metrics
  let predictedReturn = 0;
  let predictedRisk = 0;
  if (covariance) {
    for (let i = 0; i < nAssets; i++) {
      predictedReturn +=
        weights[i] * (config.architecture.outputDim === nAssets ? 0.001 : 0); // Placeholder mean
      for (let j = 0; j < nAssets; j++) {
        predictedRisk += weights[i] * weights[j] * covariance[i * nAssets + j];
      }
    }
    predictedRisk = Math.sqrt(Math.max(predictedRisk, 1e-12));
  }

  const predictedSharpe =
    predictedRisk > 0 ? predictedReturn / predictedRisk : 0;

  // Feature importance (simplified)
  const featureImportance = new Float64Array(rawFeatures.length).fill(
    1 / rawFeatures.length,
  );

  return {
    weights,
    confidence,
    modelType: model instanceof ModelEnsemble ? "ensemble" : "feedforward",
    features: featureSet,
    normalization,
    riskMetrics: {
      predictedReturn,
      predictedRisk,
      predictedSharpe,
      maxDrawdown: 0, // Placeholder
    },
    attribution: {
      featureImportance,
    },
    ensemble: ensembleResult,
  };
}

/**
 * High-level function: train and predict in one call
 */
export async function deepPortfolioAllocation(
  returns: Float64Array,
  nAssets: number,
  config: Partial<DeepAllocationConfig> = {},
  modelType: "feedforward" | "lstm" | "attention" | "ensemble" = "feedforward",
  covariance?: CovarianceMatrix,
): Promise<DeepAllocationOutput> {
  const { model, normalization } = await trainDeepAllocationModel(
    returns,
    nAssets,
    config,
    modelType,
  );

  const fullConfig: DeepAllocationConfig = {
    ...DEFAULT_DEEP_CONFIG,
    ...config,
    architecture: {
      ...DEFAULT_DEEP_CONFIG.architecture,
      ...config.architecture,
      inputDim:
        config.architecture?.inputDim ??
        nAssets *
          (config.lookbackWindow ?? DEFAULT_DEEP_CONFIG.lookbackWindow) *
          2,
      outputDim: config.architecture?.outputDim ?? nAssets,
    },
    training: {
      ...DEFAULT_DEEP_CONFIG.training,
      ...config.training,
    },
  };

  return predictDeepAllocation(
    model,
    returns,
    nAssets,
    normalization,
    fullConfig,
    covariance,
  );
}

/**
 * Online learning: update model with new data
 */
export function updateModelOnline(
  model: PortfolioModel,
  newReturns: Float64Array,
  nAssets: number,
  normalization: { mean: Float64Array; std: Float64Array },
  config: DeepAllocationConfig,
  learningRate: number = 1e-4,
): void {
  // Build feature from new data
  const featureSet = buildFeatureSet(
    newReturns,
    nAssets,
    config.lookbackWindow,
  );
  const rawFeatures = extractFeatures(featureSet, config);
  const normalizedFeatures = normalizeFeatures(rawFeatures, normalization);

  // Single step update (simplified)
  const inputTensor = tensor(normalizedFeatures, [
    1,
    normalizedFeatures.length,
  ]);
  // Target would be current optimal weights
  const targetTensor = tensor(model.predict(normalizedFeatures), [1, nAssets]);

  // One training step with lower learning rate
  // model.trainBatch(inputTensor, targetTensor); // Would need learning rate adjustment
}

/**
 * Save model to JSON-serializable format
 */
export function serializeModel(
  model: PortfolioModel | ModelEnsemble,
  normalization: { mean: Float64Array; std: Float64Array },
): string {
  if (model instanceof ModelEnsemble) {
    return JSON.stringify({
      type: "ensemble",
      models: model.models.map((m) =>
        m.getState(normalization.mean, normalization.std),
      ),
    });
  } else {
    return JSON.stringify({
      type: "single",
      model: model.getState(normalization.mean, normalization.std),
    });
  }
}

/**
 * Load model from JSON
 */
export function deserializeModel(
  json: string,
  config: DeepAllocationConfig,
): {
  model: PortfolioModel | ModelEnsemble;
  normalization: { mean: Float64Array; std: Float64Array };
} {
  const data = JSON.parse(json);

  if (data.type === "ensemble") {
    const models = data.models.map((state: any) => {
      const model = new PortfolioModel(state.architecture, config.training);
      model.loadState(state);
      return model;
    });
    return {
      model: new ModelEnsemble(
        models.map((m: PortfolioModel) => m.architecture),
        config.training,
      ),
      normalization: data.models[0].normalization,
    };
  } else {
    const model = new PortfolioModel(data.model.architecture, config.training);
    model.loadState(data.model);
    return {
      model,
      normalization: data.model.normalization,
    };
  }
}
