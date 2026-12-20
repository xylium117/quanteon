/**
 * Tests for Deep Learning Portfolio Allocation
 */

import { describe, it, expect } from "vitest";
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
  concat,
  mean,
  randomNormal,
  l2Normalize,
} from "../portfolio/deep/tensor";
import {
  PortfolioModel,
  ModelEnsemble,
  createDefaultModel,
  createLSTMModel,
  createAttentionModel,
} from "../portfolio/deep/model";
import {
  buildFeatureSet,
  createSlidingWindows,
  createTargets,
  extractFeatures,
  computeNormalizationStats,
  normalizeFeatures,
  denormalizeFeatures,
  applyRiskConstraints,
} from "../portfolio/deep/features";
import {
  trainDeepAllocationModel,
  predictDeepAllocation,
  deepPortfolioAllocation,
} from "../portfolio/deep/allocation";
import type { DeepAllocationConfig } from "../portfolio/deep/deepTypes";
import { asCovarianceMatrix, asExpectedReturns } from "../utils/linearAlgebra";

describe("Deep Learning Portfolio Allocation", () => {
  const nAssets = 5;
  const nObs = 200;
  const lookback = 30;

  // Generate sample returns data
  const returns = new Float64Array(nObs * nAssets);
  for (let t = 0; t < nObs; t++) {
    for (let i = 0; i < nAssets; i++) {
      returns[t * nAssets + i] = (Math.random() - 0.5) * 0.03;
    }
  }

  // Generate sample covariance
  const cov = new Float64Array(nAssets * nAssets);
  for (let i = 0; i < nAssets; i++) {
    for (let j = 0; j < nAssets; j++) {
      if (i === j) {
        cov[i * nAssets + j] = 0.04 + Math.random() * 0.02;
      } else {
        const corr = 0.3;
        const std_i = Math.sqrt(cov[i * nAssets + i]);
        const std_j = Math.sqrt(cov[j * nAssets + j]);
        cov[i * nAssets + j] = corr * std_i * std_j;
      }
    }
  }

  describe("Tensor Operations", () => {
    it("should create tensors", () => {
      const t = tensor([1, 2, 3, 4], [2, 2]);
      expect(t.shape).toEqual([2, 2]);
      expect(t.data.length).toBe(4);
    });

    it("should perform matrix multiplication", () => {
      const a = tensor([1, 2, 3, 4], [2, 2]);
      const b = tensor([5, 6, 7, 8], [2, 2]);
      const c = matmul(a, b);
      expect(c.shape).toEqual([2, 2]);
      // [1*5+2*7, 1*6+2*8] = [19, 22]
      // [3*5+4*7, 3*6+4*8] = [43, 50]
      expect(c.data[0]).toBeCloseTo(19);
      expect(c.data[1]).toBeCloseTo(22);
      expect(c.data[2]).toBeCloseTo(43);
      expect(c.data[3]).toBeCloseTo(50);
    });

    it("should perform element-wise addition", () => {
      const a = tensor([1, 2, 3], [3]);
      const b = tensor([4, 5, 6], [3]);
      const c = add(a, b);
      expect(c.data).toEqual(new Float64Array([5, 7, 9]));
    });

    it("should apply activation functions", () => {
      const t = tensor([-1, 0, 1, 2], [4]);
      const relu = activation(t, "relu");
      expect(relu.data[0]).toBe(0);
      expect(relu.data[1]).toBe(0);
      expect(relu.data[2]).toBe(1);
      expect(relu.data[3]).toBe(2);
    });

    it("should apply softmax", () => {
      const t = tensor([1, 2, 3], [3]);
      const sm = softmax(t);
      const sum = sm.data.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 5);
      expect(sm.data[2]).toBeGreaterThan(sm.data[1]);
      expect(sm.data[1]).toBeGreaterThan(sm.data[0]);
    });

    it("should apply dropout", () => {
      const t = tensor(new Float64Array(100).fill(1), [100]);
      const dropped = dropout(t, 0.5, true);
      const zeroCount = dropped.data.filter((v) => v === 0).length;
      expect(zeroCount).toBeGreaterThan(30);
      expect(zeroCount).toBeLessThan(70);
    });

    it("should apply layer normalization", () => {
      const t = tensor([1, 2, 3, 4, 5, 6], [2, 3]);
      const norm = layerNorm(t);
      // Check mean ~0 and std ~1 for each row
      for (let i = 0; i < 2; i++) {
        const row = norm.data.slice(i * 3, (i + 1) * 3);
        const mean = row.reduce((a, b) => a + b, 0) / 3;
        const std = Math.sqrt(row.reduce((a, b) => a + (b - mean) ** 2, 0) / 3);
        expect(Math.abs(mean)).toBeLessThan(1e-5);
        expect(Math.abs(std - 1)).toBeLessThan(1e-5);
      }
    });

    it("should initialize with Xavier/He", () => {
      const xavier = xavierNormal([10, 20]);
      const he = heNormal([10, 20]);
      expect(xavier.data.length).toBe(200);
      expect(he.data.length).toBe(200);
      // He should have larger variance for ReLU
      const xavierVar = xavier.data.reduce((a, b) => a + b * b, 0) / 200;
      const heVar = he.data.reduce((a, b) => a + b * b, 0) / 200;
      expect(heVar).toBeGreaterThan(xavierVar);
    });

    it("should concatenate tensors", () => {
      const a = tensor([1, 2], [1, 2]);
      const b = tensor([3, 4], [1, 2]);
      const c = concat([a, b], -1);
      expect(c.shape).toEqual([1, 4]);
      expect(c.data).toEqual(new Float64Array([1, 2, 3, 4]));
    });

    it("should compute mean along axis", () => {
      const t = tensor([1, 2, 3, 4, 5, 6], [2, 3]);
      const m = mean(t, 1);
      expect(m.shape).toEqual([2]);
      expect(m.data[0]).toBeCloseTo(2); // (1+2+3)/3
      expect(m.data[1]).toBeCloseTo(5); // (4+5+6)/3
    });

    it("should generate random normal", () => {
      const n = 10000;
      const t = randomNormal([n], 0, 1);
      const mean = t.data.reduce((a, b) => a + b, 0) / n;
      const std = Math.sqrt(t.data.reduce((a, b) => a + (b - mean) * (b - mean), 0) / n);
      expect(Math.abs(mean)).toBeLessThan(0.1);
      expect(Math.abs(std - 1)).toBeLessThan(0.1);
    });

    it("should L2 normalize", () => {
      const t = tensor([3, 4], [2]);
      const norm = l2Normalize(t);
      const length = Math.sqrt(norm.data[0] ** 2 + norm.data[1] ** 2);
      expect(length).toBeCloseTo(1, 5);
    });
  });

  describe("Neural Network Models", () => {
    it("should create default feedforward model", () => {
      const model = createDefaultModel(nAssets, lookback);
      expect(model).toBeInstanceOf(PortfolioModel);
      expect(model.architecture.outputDim).toBe(nAssets);
    });

    it("should create LSTM model", () => {
      const model = createLSTMModel(nAssets, lookback);
      expect(model).toBeInstanceOf(PortfolioModel);
      expect(model.architecture.outputDim).toBe(nAssets);
    });

    it("should create attention model", () => {
      const model = createAttentionModel(nAssets, lookback);
      expect(model).toBeInstanceOf(PortfolioModel);
      expect(model.architecture.outputDim).toBe(nAssets);
    });

    it("should create model ensemble", () => {
      const models = [
        createDefaultModel(nAssets, lookback),
        createDefaultModel(nAssets, lookback),
        createDefaultModel(nAssets, lookback),
      ];
      const ensemble = new ModelEnsemble(
        models.map((m) => m.architecture),
        models[0].trainingConfig,
      );
      expect(ensemble.models.length).toBe(3);
    });

    it("should forward pass", () => {
      const model = createDefaultModel(nAssets, lookback);
      const inputDim = model.architecture.inputDim;
      const input = tensor(new Float64Array(inputDim).fill(0.1), [1, inputDim]);
      const output = model.forward(input);
      expect(output.shape).toEqual([1, nAssets]);
      const sum = output.data.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 4); // Softmax output
    });

    it("should predict weights", () => {
      const model = createDefaultModel(nAssets, lookback);
      const inputDim = model.architecture.inputDim;
      const features = new Float64Array(inputDim).fill(0.1);
      const weights = model.predict(features);
      expect(weights.length).toBe(nAssets);
      const sum = weights.reduce((a: number, b: number) => a + b, 0);
      expect(sum).toBeCloseTo(1, 4);
    });

    it("should ensemble predict", () => {
      const models = [
        createDefaultModel(nAssets, lookback),
        createDefaultModel(nAssets, lookback),
      ];
      const ensemble = new ModelEnsemble(
        models.map((m) => m.architecture),
        models[0].trainingConfig,
      );
      const inputDim = models[0].architecture.inputDim;
      const features = new Float64Array(inputDim).fill(0.1);
      const result = ensemble.predict(features);
      expect(result.mean.length).toBe(nAssets);
      expect(result.std.length).toBe(nAssets);
      expect(result.individual.length).toBe(2);
    });
  });

  describe("Feature Engineering", () => {
    it("should build feature set", () => {
      const featureSet = buildFeatureSet(returns, nAssets, lookback);
      expect(featureSet.returns.length).toBe(lookback * nAssets);
      expect(featureSet.covariance.length).toBe(nAssets * nAssets);
    });

    it("should create sliding windows", () => {
      const windows = createSlidingWindows(returns, nAssets, lookback, 1, 10);
      expect(windows.length).toBeGreaterThan(0);
      expect(windows[0].returns.length).toBe(lookback * nAssets);
    });

    it("should create targets", () => {
      const windows = createSlidingWindows(returns, nAssets, lookback, 1, 10);
      const targets = createTargets(windows, nAssets);
      expect(targets.length).toBe(windows.length);
      for (const t of targets) {
        expect(t.length).toBe(nAssets);
        const sum = t.reduce((a, b) => a + b, 0);
        expect(sum).toBeCloseTo(1, 4);
        for (const w of t) {
          expect(w).toBeGreaterThanOrEqual(0);
        }
      }
    });

    it("should extract features", () => {
      const featureSet = buildFeatureSet(returns, nAssets, lookback);
      const config: DeepAllocationConfig = {
        architecture: {
          inputDim: nAssets * lookback * 2,
          outputDim: nAssets,
          layers: [],
        },
        training: {
          optimizer: "adam",
          learningRate: 1e-3,
          loss: "mse",
          batchSize: 32,
          epochs: 10,
          validationSplit: 0.2,
        },
        features: "both",
        lookbackWindow: lookback,
        rebalanceFrequency: 20,
      };
      const features = extractFeatures(featureSet, config);
      expect(features.length).toBe(lookback * nAssets * 2);
    });

    it("should compute normalization stats", () => {
      const windows = createSlidingWindows(returns, nAssets, lookback, 1, 10);
      const config: DeepAllocationConfig = {
        architecture: {
          inputDim: nAssets * lookback * 2,
          outputDim: nAssets,
          layers: [],
        },
        training: {
          optimizer: "adam",
          learningRate: 1e-3,
          loss: "mse",
          batchSize: 32,
          epochs: 10,
          validationSplit: 0.2,
        },
        features: "both",
        lookbackWindow: lookback,
        rebalanceFrequency: 20,
      };
      const stats = computeNormalizationStats(windows, config);
      expect(stats.mean.length).toBe(lookback * nAssets * 2);
      expect(stats.std.length).toBe(lookback * nAssets * 2);
      for (const s of stats.std) {
        expect(s).toBeGreaterThan(0);
      }
    });

    it("should normalize and denormalize", () => {
      const features = new Float64Array([1, 2, 3, 4, 5]);
      const stats = {
        mean: new Float64Array([3, 3, 3, 3, 3]),
        std: new Float64Array([2, 2, 2, 2, 2]),
      };
      const normalized = normalizeFeatures(features, stats);
      expect(normalized[0]).toBeCloseTo(-1);
      expect(normalized[2]).toBeCloseTo(0);
      expect(normalized[4]).toBeCloseTo(1);
      const denormalized = denormalizeFeatures(normalized, stats);
      expect(denormalized).toEqual(features);
    });

    it("should apply risk constraints", () => {
      const weights = new Float64Array([0.5, 0.3, 0.2, 0.0, 0.0]);
      const constraints = { maxWeight: 0.4, minWeight: 0.05, maxLeverage: 1.0 };
      const constrained = applyRiskConstraints(weights, constraints);
      expect(constrained[0]).toBeCloseTo(0.4); // Capped at maxWeight
      expect(constrained[1]).toBeCloseTo(0.3);
      expect(constrained[2]).toBeCloseTo(0.2);
      expect(constrained[3]).toBeCloseTo(0.05); // Floored at minWeight
      expect(constrained[4]).toBeCloseTo(0.05); // Floored at minWeight
      const sum = constrained.reduce((a: number, b: number) => a + b, 0);
      expect(sum).toBeCloseTo(1, 4);
    });
  });

  describe("Deep Allocation (Integration)", () => {
    it("should train and predict (fast test with minimal epochs)", async () => {
      const config: Partial<DeepAllocationConfig> = {
        architecture: {
          inputDim: nAssets * lookback * 2,
          outputDim: nAssets,
          layers: [
            { type: "dense", units: 32, activation: "relu", dropoutRate: 0.1 },
            { type: "dense", units: nAssets, activation: "softmax" },
          ],
        },
        training: {
          optimizer: "adam",
          learningRate: 1e-2,
          loss: "mse",
          batchSize: 16,
          epochs: 3, // Very few epochs for test speed
          validationSplit: 0.2,
        },
        features: "returns",
        lookbackWindow: lookback,
        rebalanceFrequency: 20,
      };

      const { model, normalization } = await trainDeepAllocationModel(
        returns,
        nAssets,
        config,
        "feedforward",
      );

      expect(model).toBeDefined();
      expect(normalization.mean.length).toBe(nAssets * lookback);
      expect(normalization.std.length).toBe(nAssets * lookback);

      // Predict
      const result = predictDeepAllocation(
        model,
        returns,
        nAssets,
        normalization,
        {
          ...DEFAULT_DEEP_CONFIG,
          ...config,
          architecture: {
            ...DEFAULT_DEEP_CONFIG.architecture,
            ...config.architecture!,
          },
          training: { ...DEFAULT_DEEP_CONFIG.training, ...config.training! },
        } as DeepAllocationConfig,
        asCovarianceMatrix(cov),
      );

      expect(result.weights.length).toBe(nAssets);
      const sum = result.weights.reduce((a, b) => a + b, 0);
      expect(sum).toBeCloseTo(1, 3);
      expect(result.confidence).toBeGreaterThan(0);
    }, 10000);

    it("should work with LSTM model type", async () => {
      const config: Partial<DeepAllocationConfig> = {
        architecture: {
          inputDim: nAssets,
          outputDim: nAssets,
          layers: [
            { type: "lstm", units: 16, returnSequences: false },
            { type: "dense", units: nAssets, activation: "softmax" },
          ],
        },
        training: {
          optimizer: "adam",
          learningRate: 1e-2,
          loss: "mse",
          batchSize: 16,
          epochs: 2,
          validationSplit: 0.2,
        },
        features: "returns",
        lookbackWindow: lookback,
        rebalanceFrequency: 20,
      };

      const { model } = await trainDeepAllocationModel(
        returns,
        nAssets,
        config,
        "lstm",
      );

      expect(model).toBeDefined();
    }, 10000);
  });
});

// Re-export default config for tests
import { DEFAULT_DEEP_CONFIG } from "../portfolio/deep/deepTypes";
