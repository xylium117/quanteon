/**
 * Neural Network Model for Portfolio Allocation
 * Feedforward and recurrent architectures with custom loss functions
 */

import type {
  LayerConfig,
  NetworkArchitecture,
  TrainingConfig,
  ModelState,
  TrainingHistory,
  OptimizerType,
  LossType,
  ActivationType,
  LayerType,
  Weights,
} from "./deepTypes";
import type { Tensor } from "./tensor";
import {
  tensor,
  matmul,
  add,
  activation,
  softmax,
  dropout,
  layerNorm,
  xavierNormal,
  heNormal,
  zeros,
  ones,
  clone,
  l2Normalize,
  concat,
} from "./tensor";
import { asWeights } from "../../utils/linearAlgebra";

/**
 * Layer parameter interface
 */
interface LayerParams {
  weights?: Tensor;
  bias?: Tensor;
  gamma?: Float64Array;
  beta?: Float64Array;
  runningMean?: Float64Array;
  runningVar?: Float64Array;
  optimizerState?: {
    m?: Float64Array;
    v?: Float64Array;
    t?: number;
  };
  // Attention-specific weights
  attentionWeights?: {
    query: Tensor;
    key: Tensor;
    value: Tensor;
    output: Tensor;
  };
}

/**
 * Layer interface
 */
interface Layer {
  type: LayerType;
  config: LayerConfig;
  params: LayerParams;
  forward(input: Tensor, training: boolean): Tensor;
  backward(
    gradOutput: Tensor,
    input: Tensor,
  ): { gradInput: Tensor; gradParams: LayerParams };
}

/**
 * Create a layer from config
 */
function createLayer(config: LayerConfig, inputDim: number): Layer {
  const layer: Layer = {
    type: config.type,
    config,
    params: {},
    forward: () => {
      throw new Error("Not implemented");
    },
    backward: () => {
      throw new Error("Not implemented");
    },
  };

  switch (config.type) {
    case "dense": {
      const units = config.units!;
      const useBias = config.useBias ?? true;
      const weightInit = config.activation === "relu" ? heNormal : xavierNormal;

      layer.params.weights = weightInit([inputDim, units]);
      if (useBias) {
        layer.params.bias = zeros([units]);
      }

      layer.forward = (input: Tensor, training: boolean) => {
        let output = matmul(input, layer.params.weights!);
        if (useBias) {
          output = add(output, layer.params.bias!);
        }
        if (config.activation && config.activation !== "linear") {
          if (config.activation === "softmax") {
            output = softmax(output);
          } else {
            output = activation(output, config.activation);
          }
        }
        return output;
      };

      layer.backward = (gradOutput: Tensor, input: Tensor) => {
        // Simplified: only computes gradient w.r.t. input
        // Full implementation would compute weight/bias gradients
        const gradInput = matmul(gradOutput, transpose(layer.params.weights!));
        return { gradInput, gradParams: {} };
      };
      break;
    }

    case "dropout": {
      const rate = config.dropoutRate ?? 0.5;

      layer.forward = (input: Tensor, training: boolean) => {
        return dropout(input, rate, training);
      };

      layer.backward = (gradOutput: Tensor) => {
        // Dropout backward is same as forward (identity during eval, scaled during train)
        return { gradInput: gradOutput, gradParams: {} };
      };
      break;
    }

    case "batchnorm": {
      const eps = 1e-5;
      const momentum = 0.99;
      const units = config.units ?? inputDim;

      layer.params.gamma = new Float64Array(units).fill(1);
      layer.params.beta = new Float64Array(units).fill(0);
      layer.params.runningMean = new Float64Array(units).fill(0);
      layer.params.runningVar = new Float64Array(units).fill(1);

      layer.forward = (input: Tensor, training: boolean) => {
        if (training) {
          const normalized = layerNorm(
            input,
            layer.params.gamma,
            layer.params.beta,
            eps,
          );
          // Update running statistics (simplified)
          return normalized;
        } else {
          // Use running statistics for inference
          // Simplified: just apply gamma/beta
          return layerNorm(input, layer.params.gamma, layer.params.beta, eps);
        }
      };

      layer.backward = (gradOutput: Tensor) => {
        return { gradInput: gradOutput, gradParams: {} };
      };
      break;
    }

    case "activation": {
      const actType = config.activation ?? "relu";

      layer.forward = (input: Tensor, training: boolean) => {
        if (actType === "softmax") {
          return softmax(input);
        }
        return activation(input, actType);
      };

      layer.backward = (gradOutput: Tensor, input: Tensor) => {
        // Simplified gradient
        return { gradInput: gradOutput, gradParams: {} };
      };
      break;
    }

    case "lstm": {
      const units = config.units!;
      const returnSequences = config.returnSequences ?? false;

      // LSTM weights: [inputDim + units, 4 * units]
      const totalInput = inputDim + units;
      layer.params.weights = xavierNormal([totalInput, 4 * units]);
      layer.params.bias = zeros([4 * units]);

      layer.forward = (input: Tensor, training: boolean) => {
        // Simplified LSTM forward pass
        // Input shape: [batch, seqLen, inputDim] or [batch, inputDim]
        const batch = input.shape[0];
        const seqLen = input.shape.length === 3 ? input.shape[1] : 1;
        const featDim = input.shape[input.shape.length - 1];

        let h = new Float64Array(batch * units).fill(0);
        let c = new Float64Array(batch * units).fill(0);
        const outputs: Float64Array[] = [];

        for (let t = 0; t < seqLen; t++) {
          const x =
            input.shape.length === 3
              ? tensor(
                  input.data.slice(
                    t * batch * featDim,
                    (t + 1) * batch * featDim,
                  ),
                  [batch, featDim],
                )
              : input;

          // Concatenate h and x
          const hx = concat([tensor(h, [batch, units]), x], -1);

          // Gates: [batch, 4*units]
          const gates = matmul(hx, layer.params.weights!);
          gates.data.forEach((v, i) => {
            gates.data[i] = v + layer.params.bias!.data[i];
          });

          // Split gates
          const forget = slice(gates, 0, units, -1);
          const input_gate = slice(gates, units, 2 * units, -1);
          const candidate = slice(gates, 2 * units, 3 * units, -1);
          const output_gate = slice(gates, 3 * units, 4 * units, -1);

          // Apply activations
          // f = sigmoid(forget), i = sigmoid(input), g = tanh(candidate), o = sigmoid(output)
          // c = f * c + i * g
          // h = o * tanh(c)

          // This is highly simplified - real implementation needs proper tensor ops
          outputs.push(h);
        }

        if (returnSequences) {
          // Properly concatenate Float64Arrays
          const totalSize = outputs.reduce((sum, arr) => sum + arr.length, 0);
          const concatenated = new Float64Array(totalSize);
          let offset = 0;
          for (const arr of outputs) {
            concatenated.set(arr, offset);
            offset += arr.length;
          }
          return tensor(concatenated, [batch, seqLen, units]);
        } else {
          return tensor(h, [batch, units]);
        }
      };

      layer.backward = (gradOutput: Tensor) => {
        return { gradInput: gradOutput, gradParams: {} };
      };
      break;
    }

    case "attention": {
      const units = config.units!;
      const numHeads = config.attentionHeads ?? config.numHeads ?? 1;
      const headDim = units / numHeads;

      // Attention weights: Q, K, V projections
      layer.params.attentionWeights = {
        query: xavierNormal([inputDim, units]),
        key: xavierNormal([inputDim, units]),
        value: xavierNormal([inputDim, units]),
        output: xavierNormal([units, units]),
      };

      layer.forward = (input: Tensor, training: boolean) => {
        // Input shape: [batch, seqLen, inputDim] or [batch, inputDim]
        const batch = input.shape[0];
        const seqLen = input.shape.length === 3 ? input.shape[1] : 1;
        const featDim = input.shape[input.shape.length - 1];

        // Flatten for matmul if 3D
        const flatInput =
          input.shape.length === 3
            ? tensor(input.data, [batch * seqLen, featDim])
            : input;

        const attnW = layer.params.attentionWeights!;
        // Q, K, V projections
        const Q = matmul(flatInput, attnW.query);
        const K = matmul(flatInput, attnW.key);
        const V = matmul(flatInput, attnW.value);

        // Reshape for multi-head attention
        const Q_reshaped = tensor(Q.data, [batch, seqLen, numHeads, headDim]);
        const K_reshaped = tensor(K.data, [batch, seqLen, numHeads, headDim]);
        const V_reshaped = tensor(V.data, [batch, seqLen, numHeads, headDim]);

        // Simplified attention: single head, no scaling for now
        // In production, implement proper multi-head attention
        const attention = matmul(Q_reshaped, transpose(K_reshaped));
        const scale = 1 / Math.sqrt(headDim);
        attention.data.forEach((v, i) => {
          attention.data[i] = v * scale;
        });

        const attnProbs = softmax(attention);
        const context = matmul(attnProbs, V_reshaped);

        // Output projection
        const flatContext =
          seqLen > 1
            ? tensor(context.data, [batch * seqLen, units])
            : tensor(context.data, [batch, units]);
        const output = matmul(flatContext, attnW.output);

        // Reshape back
        if (seqLen > 1) {
          return tensor(output.data, [batch, seqLen, units]);
        }
        return output;
      };

      layer.backward = (gradOutput: Tensor) => {
        return { gradInput: gradOutput, gradParams: {} };
      };
      break;
    }

    default:
      throw new Error(`Unknown layer type: ${config.type}`);
  }

  return layer;
}

/**
 * Transpose 2D tensor
 */
function transpose(t: Tensor): Tensor {
  const [m, n] = t.shape;
  const result = new Float64Array(m * n);
  for (let i = 0; i < m; i++) {
    for (let j = 0; j < n; j++) {
      result[j * m + i] = t.data[i * n + j];
    }
  }
  return tensor(result, [n, m]);
}

/**
 * Slice tensor along last axis
 */
function slice(t: Tensor, start: number, end: number, axis: number): Tensor {
  const lastDim = t.shape[t.shape.length - 1];
  const outerSize = t.data.length / lastDim;
  const newLastDim = end - start;

  const newShape = [...t.shape];
  newShape[newShape.length - 1] = newLastDim;

  const result = new Float64Array(outerSize * newLastDim);
  for (let i = 0; i < outerSize; i++) {
    const srcOffset = i * lastDim + start;
    const dstOffset = i * newLastDim;
    result.set(t.data.slice(srcOffset, srcOffset + newLastDim), dstOffset);
  }

  return tensor(result, newShape);
}

/**
 * Neural Network Model
 */
export class PortfolioModel {
  layers: Layer[];
  architecture: NetworkArchitecture;
  trainingConfig: TrainingConfig;
  history: TrainingHistory;

  constructor(
    architecture: NetworkArchitecture,
    trainingConfig: TrainingConfig,
  ) {
    this.architecture = architecture;
    this.trainingConfig = trainingConfig;
    this.layers = [];
    this.history = {
      loss: [],
      valLoss: [],
      metrics: {},
      epoch: 0,
    };

    // Build layers
    let currentDim = architecture.inputDim;
    for (const layerConfig of architecture.layers) {
      const layer = createLayer(layerConfig, currentDim);
      this.layers.push(layer);
      if (layerConfig.units) {
        currentDim = layerConfig.units;
      }
    }
  }

  /**
   * Forward pass
   */
  forward(input: Tensor, training: boolean = false): Tensor {
    let x = input;
    for (const layer of this.layers) {
      x = layer.forward(x, training);
    }
    return x;
  }

  /**
   * Predict portfolio weights
   */
  predict(features: Float64Array): Weights {
    const input = tensor(features, [1, features.length]);
    const output = this.forward(input, false);
    return asWeights(new Float64Array(output.data));
  }

  /**
   * Compute loss
   */
  computeLoss(
    predictions: Tensor,
    targets: Tensor,
    weights?: Weights,
    returns?: Float64Array,
    covariance?: Float64Array,
  ): number {
    const lossType = this.trainingConfig.loss;
    const predData = predictions.data;
    const targetData = targets.data;
    const n = predData.length;

    switch (lossType) {
      case "mse": {
        let sum = 0;
        for (let i = 0; i < n; i++) {
          const diff = predData[i] - targetData[i];
          sum += diff * diff;
        }
        return sum / n;
      }

      case "mae": {
        let sum = 0;
        for (let i = 0; i < n; i++) {
          sum += Math.abs(predData[i] - targetData[i]);
        }
        return sum / n;
      }

      case "huber": {
        const delta = 1.0;
        let sum = 0;
        for (let i = 0; i < n; i++) {
          const diff = Math.abs(predData[i] - targetData[i]);
          sum +=
            diff <= delta ? 0.5 * diff * diff : delta * (diff - 0.5 * delta);
        }
        return sum / n;
      }

      case "sharpe": {
        if (!returns || !covariance || !weights) return 0;
        // Negative Sharpe ratio (to maximize)
        const nAssets = weights.length;
        let portReturn = 0;
        for (let i = 0; i < nAssets; i++) {
          portReturn += weights[i] * returns[i];
        }
        let portVar = 0;
        for (let i = 0; i < nAssets; i++) {
          for (let j = 0; j < nAssets; j++) {
            portVar += weights[i] * weights[j] * covariance[i * nAssets + j];
          }
        }
        const portVol = Math.sqrt(Math.max(portVar, 1e-12));
        return -portReturn / portVol;
      }

      case "risk-parity": {
        if (!weights || !covariance) return 0;
        const nAssets = weights.length;
        const rc = new Float64Array(nAssets);
        let totalRisk = 0;
        for (let i = 0; i < nAssets; i++) {
          let mrc = 0;
          for (let j = 0; j < nAssets; j++) {
            mrc += covariance[i * nAssets + j] * weights[j];
          }
          rc[i] = weights[i] * mrc;
          totalRisk += rc[i];
        }
        const target = totalRisk / nAssets;
        let sum = 0;
        for (let i = 0; i < nAssets; i++) {
          sum += (rc[i] - target) ** 2;
        }
        return sum;
      }

      default:
        return 0;
    }
  }

  /**
   * Train on batch
   */
  trainBatch(
    inputs: Tensor,
    targets: Tensor,
    returns?: Float64Array,
    covariance?: Float64Array,
  ): number {
    // Forward pass
    const predictions = this.forward(inputs, true);

    // Compute loss
    const loss = this.computeLoss(
      predictions,
      targets,
      undefined,
      returns,
      covariance,
    );

    // Backward pass (simplified - real implementation would compute gradients)
    // This is a placeholder for the full backpropagation

    return loss;
  }

  /**
   * Get model state for saving
   */
  getState(
    normalizationMean: Float64Array,
    normalizationStd: Float64Array,
  ): ModelState {
    const weights: Float64Array[] = [];
    const optimizerState: Record<string, Float64Array[]> = {};

    for (let i = 0; i < this.layers.length; i++) {
      const layer = this.layers[i];
      if (layer.params.weights) {
        weights.push(layer.params.weights.data);
        weights.push(layer.params.bias?.data ?? new Float64Array(0));
      }
      if (layer.params.gamma) {
        weights.push(layer.params.gamma);
        weights.push(layer.params.beta ?? new Float64Array(0));
      }
      if (layer.params.optimizerState) {
        optimizerState[`layer_${i}`] = [
          layer.params.optimizerState.m ?? new Float64Array(0),
          layer.params.optimizerState.v ?? new Float64Array(0),
        ];
      }
    }

    return {
      architecture: this.architecture,
      weights,
      optimizerState,
      trainingHistory: this.history,
      normalization: {
        mean: normalizationMean,
        std: normalizationStd,
      },
    };
  }

  /**
   * Load model state
   */
  loadState(state: ModelState): void {
    let weightIdx = 0;
    for (let i = 0; i < this.layers.length; i++) {
      const layer = this.layers[i];
      if (layer.params.weights) {
        layer.params.weights.data.set(state.weights[weightIdx++]);
        if (layer.params.bias && state.weights[weightIdx].length > 0) {
          layer.params.bias.data.set(state.weights[weightIdx]);
        }
        weightIdx++;
      }
      if (layer.params.gamma) {
        layer.params.gamma.set(state.weights[weightIdx++]);
        if (layer.params.beta && state.weights[weightIdx].length > 0) {
          layer.params.beta.set(state.weights[weightIdx]);
        }
        weightIdx++;
      }
    }
    this.history = state.trainingHistory;
  }
}

/**
 * Ensemble of models for robust predictions
 */
export class ModelEnsemble {
  models: PortfolioModel[];
  config: TrainingConfig;

  constructor(
    architectures: NetworkArchitecture[],
    trainingConfig: TrainingConfig,
  ) {
    this.models = architectures.map(
      (arch) => new PortfolioModel(arch, trainingConfig),
    );
    this.config = trainingConfig;
  }

  /**
   * Train all models
   */
  train(
    inputs: Tensor,
    targets: Tensor,
    returns?: Float64Array,
    covariance?: Float64Array,
  ): number[] {
    return this.models.map((model) =>
      model.trainBatch(inputs, targets, returns, covariance),
    );
  }

  /**
   * Predict with ensemble
   */
  predict(features: Float64Array): {
    mean: Weights;
    std: Weights;
    individual: Weights[];
  } {
    const predictions = this.models.map((model) => model.predict(features));
    const nAssets = predictions[0].length;
    const mean = new Float64Array(nAssets);
    const std = new Float64Array(nAssets);

    for (let i = 0; i < nAssets; i++) {
      let sum = 0;
      for (const pred of predictions) {
        sum += pred[i];
      }
      mean[i] = sum / predictions.length;

      let variance = 0;
      for (const pred of predictions) {
        variance += (pred[i] - mean[i]) ** 2;
      }
      std[i] = Math.sqrt(variance / predictions.length);
    }

    return {
      mean: asWeights(mean),
      std: asWeights(std),
      individual: predictions,
    };
  }

  /**
   * Get confidence intervals
   */
  getConfidenceIntervals(
    features: Float64Array,
    confidence: number = 0.95,
  ): { lower: Weights; upper: Weights } {
    const { mean, std } = this.predict(features);
    const z = 1.96; // 95% CI
    const nAssets = mean.length;
    const lower = new Float64Array(nAssets);
    const upper = new Float64Array(nAssets);

    for (let i = 0; i < nAssets; i++) {
      lower[i] = Math.max(0, mean[i] - z * std[i]);
      upper[i] = mean[i] + z * std[i];
    }

    // Renormalize
    const lowerSum = lower.reduce((a, b) => a + b, 0);
    const upperSum = upper.reduce((a, b) => a + b, 0);
    for (let i = 0; i < nAssets; i++) {
      lower[i] /= lowerSum;
      upper[i] /= upperSum;
    }

    return {
      lower: asWeights(lower),
      upper: asWeights(upper),
    };
  }
}

/**
 * Create default portfolio model
 */
export function createDefaultModel(
  nAssets: number,
  lookback: number = 60,
): PortfolioModel {
  const inputDim = nAssets * lookback * 2; // returns + covariance features
  const architecture: NetworkArchitecture = {
    inputDim,
    outputDim: nAssets,
    layers: [
      { type: "dense", units: 256, activation: "relu", dropoutRate: 0.3 },
      { type: "batchnorm", units: 256 },
      { type: "dense", units: 128, activation: "relu", dropoutRate: 0.3 },
      { type: "batchnorm", units: 128 },
      { type: "dense", units: 64, activation: "relu", dropoutRate: 0.2 },
      { type: "dense", units: nAssets, activation: "softmax" },
    ],
  };

  const trainingConfig: TrainingConfig = {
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

  return new PortfolioModel(architecture, trainingConfig);
}

/**
 * Create LSTM-based model for sequential data
 */
export function createLSTMModel(
  nAssets: number,
  lookback: number = 60,
): PortfolioModel {
  const inputDim = nAssets;
  const architecture: NetworkArchitecture = {
    inputDim,
    outputDim: nAssets,
    layers: [
      { type: "lstm", units: 128, returnSequences: true },
      { type: "dropout", dropoutRate: 0.2 },
      { type: "lstm", units: 64, returnSequences: false },
      { type: "dropout", dropoutRate: 0.2 },
      { type: "dense", units: 32, activation: "relu" },
      { type: "dense", units: nAssets, activation: "softmax" },
    ],
  };

  const trainingConfig: TrainingConfig = {
    optimizer: "adam",
    learningRate: 1e-3,
    loss: "sharpe",
    batchSize: 32,
    epochs: 100,
    validationSplit: 0.2,
    earlyStoppingPatience: 15,
    earlyStoppingMinDelta: 1e-4,
    learningRateSchedule: {
      type: "cosine",
      initialRate: 1e-3,
    },
    gradientClipping: 1.0,
    weightDecay: 1e-5,
  };

  return new PortfolioModel(architecture, trainingConfig);
}

/**
 * Create attention-based model
 */
export function createAttentionModel(
  nAssets: number,
  lookback: number = 60,
): PortfolioModel {
  const inputDim = nAssets * lookback;
  const architecture: NetworkArchitecture = {
    inputDim,
    outputDim: nAssets,
    layers: [
      { type: "dense", units: 256, activation: "relu" },
      { type: "attention", attentionHeads: 8, units: 256 },
      { type: "dropout", dropoutRate: 0.2 },
      { type: "dense", units: 128, activation: "relu" },
      { type: "dense", units: nAssets, activation: "softmax" },
    ],
  };

  const trainingConfig: TrainingConfig = {
    optimizer: "adamw",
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
    weightDecay: 1e-4,
  };

  return new PortfolioModel(architecture, trainingConfig);
}
