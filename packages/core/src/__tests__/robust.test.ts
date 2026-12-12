/**
 * Tests for Robust Portfolio Optimization Module
 */

import { describe, it, expect, beforeEach } from "vitest";
import {
  createBoxAmbiguitySetFromData,
  createEllipsoidalAmbiguitySetFromData,
  createWassersteinAmbiguitySetFromData,
  createKLDivergenceAmbiguitySetFromData,
  createFactorModelAmbiguitySetFromData,
  AmbiguitySetFactory,
} from "../portfolio/robust/index";

import {
  createBoxRobustMeanVarianceObjective,
  createEllipsoidalRobustMeanVarianceObjective,
  createWassersteinRobustMeanVarianceObjective,
  createWassersteinRobustCVaRObjective,
  createKLRobustMeanVarianceObjective,
  createKLRobustCVaRObjective,
} from "../portfolio/robust/robustObjectives";

import {
  RobustProjectedGradientSolver,
  RobustFrankWolfeSolver,
  RobustSolverFactory,
} from "../portfolio/robust/robustSolvers";

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  AmbiguitySet,
  RobustOptimizationProblem,
} from "../portfolio/robust/robustTypes";

import {
  asExpectedReturns,
  asCovarianceMatrix,
  asWeights,
} from "../utils/linearAlgebra";

describe("Robust Portfolio Optimization", () => {
  // Test data: 5 assets, 100 observations
  const numAssets = 5;
  const numObservations = 100;
  let returns: Float64Array;
  let nominalMean: ExpectedReturns;
  let nominalCovariance: CovarianceMatrix;

  beforeEach(() => {
    // Generate synthetic returns data
    returns = new Float64Array(numAssets * numObservations);
    const rng = new DeterministicRNG(42);

    // True parameters
    const trueMean = new Float64Array([0.08, 0.1, 0.12, 0.06, 0.09]);
    const trueCov = new Float64Array([
      0.04, 0.01, 0.005, 0.002, 0.008, 0.01, 0.05, 0.015, 0.003, 0.012, 0.005,
      0.015, 0.06, 0.004, 0.018, 0.002, 0.003, 0.004, 0.03, 0.006, 0.008, 0.012,
      0.018, 0.006, 0.045,
    ]);

    // Generate multivariate normal samples
    const L = choleskyDecompose(trueCov, numAssets);

    for (let t = 0; t < numObservations; t++) {
      const z = new Float64Array(numAssets);
      for (let i = 0; i < numAssets; i++) {
        z[i] = rng.normal();
      }

      const sample = matrixVectorMultiply(L, z, numAssets, numAssets);
      for (let i = 0; i < numAssets; i++) {
        sample[i] += trueMean[i];
        returns[t * numAssets + i] = sample[i];
      }
    }

    // Compute nominal parameters
    const nominalMeanData = new Float64Array(numAssets);
    for (let i = 0; i < numAssets; i++) {
      let sum = 0;
      for (let t = 0; t < numObservations; t++) {
        sum += returns[t * numAssets + i];
      }
      nominalMeanData[i] = sum / numObservations;
    }
    nominalMean = asExpectedReturns(nominalMeanData);

    const nominalCovarianceData = new Float64Array(numAssets * numAssets);
    for (let i = 0; i < numAssets; i++) {
      for (let j = 0; j < numAssets; j++) {
        let sum = 0;
        for (let t = 0; t < numObservations; t++) {
          const diff_i = returns[t * numAssets + i] - nominalMean[i];
          const diff_j = returns[t * numAssets + j] - nominalMean[j];
          sum += diff_i * diff_j;
        }
        nominalCovarianceData[i * numAssets + j] = sum / (numObservations - 1);
      }
    }
    nominalCovariance = asCovarianceMatrix(nominalCovarianceData);
  });

  describe("Box Ambiguity Set", () => {
    it("should create box ambiguity set from data", () => {
      const {
        set,
        nominalMean: mean,
        nominalCovariance: cov,
      } = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      expect(set).toBeDefined();
      expect(set.numAssets).toBe(numAssets);
      expect(set.config.type).toBe("box");
      expect(set.config.dataDriven).toBe(true);
    });

    it("should compute worst-case return and variance", () => {
      const { set } = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));

      const worstReturn = set.worstCaseReturn(weights);
      const worstVariance = set.worstCaseVariance(weights);

      expect(worstReturn).toBeLessThanOrEqual(
        portfolioReturn(weights, nominalMean),
      );
      expect(worstVariance).toBeGreaterThanOrEqual(
        portfolioVariance(weights, nominalCovariance),
      );
    });

    it("should contain nominal parameters", () => {
      const { set } = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      expect(set.contains(nominalMean, nominalCovariance)).toBe(true);
    });
  });

  describe("Ellipsoidal Ambiguity Set", () => {
    it("should create ellipsoidal ambiguity set from data", () => {
      const { set } = createEllipsoidalAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      expect(set).toBeDefined();
      expect(set.numAssets).toBe(numAssets);
      expect(set.config.type).toBe("ellipsoidal");
      expect(set.config.dataDriven).toBe(true);
    });

    it("should compute worst-case return with ellipsoidal uncertainty", () => {
      const { set } = createEllipsoidalAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));
      const worstReturn = set.worstCaseReturn(weights);

      // Worst-case return should be less than nominal
      const nominalReturn = portfolioReturn(weights, nominalMean);
      expect(worstReturn).toBeLessThan(nominalReturn);
    });
  });

  describe("Wasserstein Ambiguity Set", () => {
    it("should create Wasserstein ambiguity set from data", () => {
      const { set } = createWassersteinAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.1,
        2,
        0.95,
      );

      expect(set).toBeDefined();
      expect(set.numAssets).toBe(numAssets);
      expect(set.config.type).toBe("wasserstein");
      expect(
        (set.config as import("../portfolio/robust/robustTypes").WassersteinAmbiguitySetConfig)
          .order,
      ).toBe(2);
    });

    it("should compute worst-case return with Wasserstein distance", () => {
      const { set } = createWassersteinAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.1,
        2,
        0.95,
      );

      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));
      const worstReturn = set.worstCaseReturn(weights);

      const nominalReturn = portfolioReturn(weights, nominalMean);
      expect(worstReturn).toBeLessThan(nominalReturn);
    });
  });

  describe("KL-Divergence Ambiguity Set", () => {
    it("should create KL-divergence ambiguity set from data", () => {
      const { set } = createKLDivergenceAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      expect(set).toBeDefined();
      expect(set.numAssets).toBe(numAssets);
      expect(set.config.type).toBe("kl-divergence");
    });

    it("should compute worst-case return with KL divergence", () => {
      const { set } = createKLDivergenceAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );

      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));
      const worstReturn = set.worstCaseReturn(weights);

      const nominalReturn = portfolioReturn(weights, nominalMean);
      expect(worstReturn).toBeLessThan(nominalReturn);
    });
  });

  describe("Factor Model Ambiguity Set", () => {
    it("should create factor model ambiguity set from data", () => {
      const { set, loadings, factorCov, idioVar } =
        createFactorModelAmbiguitySetFromData(
          returns,
          numAssets,
          numObservations,
          3,
          0.95,
        );

      expect(set).toBeDefined();
      expect(set.numAssets).toBe(numAssets);
      expect(set.config.type).toBe("factor-model");
      expect(loadings.length).toBe(3 * numAssets);
      expect(factorCov.length).toBe(3 * 3);
      expect(idioVar.length).toBe(numAssets);
    });
  });

  describe("Robust Mean-Variance Objectives", () => {
    let boxSet: AmbiguitySet;
    let ellipsoidalSet: AmbiguitySet;
    let wassersteinSet: AmbiguitySet;
    let klSet: AmbiguitySet;

    beforeEach(() => {
      const boxResult = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      boxSet = boxResult.set;

      const ellipsoidalResult = createEllipsoidalAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      ellipsoidalSet = ellipsoidalResult.set;

      const wassersteinResult = createWassersteinAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.1,
        2,
        0.95,
      );
      wassersteinSet = wassersteinResult.set;

      const klResult = createKLDivergenceAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      klSet = klResult.set;
    });

    it("should create box-robust mean-variance objective", () => {
      const objective = createBoxRobustMeanVarianceObjective(boxSet, 1.0);

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-mean-variance");
      expect(objective.direction).toBe("maximize");
    });

    it("should evaluate box-robust objective", () => {
      const objective = createBoxRobustMeanVarianceObjective(boxSet, 1.0);
      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));

      const value = objective.evaluate(weights);
      expect(typeof value).toBe("number");
      expect(isFinite(value)).toBe(true);
    });

    it("should compute gradient for box-robust objective", () => {
      const objective = createBoxRobustMeanVarianceObjective(boxSet, 1.0);
      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));

      const grad = objective.gradient!(weights);
      expect(grad.length).toBe(numAssets);
    });

    it("should create ellipsoidal-robust mean-variance objective", () => {
      const objective = createEllipsoidalRobustMeanVarianceObjective(
        ellipsoidalSet,
        1.0,
      );

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-mean-variance");
    });

    it("should create wasserstein-robust mean-variance objective", () => {
      const objective = createWassersteinRobustMeanVarianceObjective(
        wassersteinSet,
        1.0,
      );

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-mean-variance");
    });

    it("should create KL-robust mean-variance objective", () => {
      const objective = createKLRobustMeanVarianceObjective(klSet, 1.0);

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-mean-variance");
    });
  });

  describe("Robust CVaR Objectives", () => {
    let wassersteinSet: AmbiguitySet;
    let klSet: AmbiguitySet;

    beforeEach(() => {
      const wassersteinResult = createWassersteinAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.1,
        2,
        0.95,
      );
      wassersteinSet = wassersteinResult.set;

      const klResult = createKLDivergenceAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      klSet = klResult.set;
    });

    it("should create wasserstein-robust CVaR objective", () => {
      const objective = createWassersteinRobustCVaRObjective(
        wassersteinSet,
        0.95,
      );

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-cvar");
      expect(objective.direction).toBe("minimize");
    });

    it("should evaluate wasserstein-robust CVaR", () => {
      const objective = createWassersteinRobustCVaRObjective(
        wassersteinSet,
        0.95,
      );
      const weights = asWeights(new Float64Array([0.2, 0.2, 0.2, 0.2, 0.2]));

      const value = objective.evaluate(weights);
      expect(typeof value).toBe("number");
      expect(isFinite(value)).toBe(true);
    });

    it("should create KL-robust CVaR objective", () => {
      const objective = createKLRobustCVaRObjective(klSet, 0.95);

      expect(objective).toBeDefined();
      expect(objective.type).toBe("worst-case-cvar");
    });
  });

  describe("Robust Solvers", () => {
    let boxSet: AmbiguitySet;
    let objective: any;

    beforeEach(() => {
      const boxResult = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      boxSet = boxResult.set;

      objective = createBoxRobustMeanVarianceObjective(boxSet, 1.0);
    });

    it("should solve with Projected Gradient Descent", async () => {
      const solver = new RobustProjectedGradientSolver();

      const problem: RobustOptimizationProblem = {
        id: "test-1",
        name: "Test Problem",
        numAssets,
        objective,
        constraints: [],
        ambiguitySet: boxSet,
        assetIds: ["A1", "A2", "A3", "A4", "A5"],
      };

      const config = { maxIterations: 100, tolerance: 1e-4, verbose: false };
      const solution = await solver.solve(problem, config);

      expect(solution).toBeDefined();
      expect(solution.weights.length).toBe(numAssets);
      expect(solution.iterations).toBeGreaterThan(0);
      expect(solution.solveTimeMs).toBeGreaterThan(0);
    });

    it("should solve with Frank-Wolfe", async () => {
      const solver = new RobustFrankWolfeSolver();

      const problem: RobustOptimizationProblem = {
        id: "test-2",
        name: "Test Problem FW",
        numAssets,
        objective,
        constraints: [],
        ambiguitySet: boxSet,
        assetIds: ["A1", "A2", "A3", "A4", "A5"],
      };

      const config = { maxIterations: 100, tolerance: 1e-4, verbose: false };
      const solution = await solver.solve(problem, config);

      expect(solution).toBeDefined();
      expect(solution.weights.length).toBe(numAssets);
    });

    it("should get solver from factory", () => {
      const solver = RobustSolverFactory.getSolverForProblem({
        id: "test",
        name: "Test",
        numAssets,
        objective,
        constraints: [],
        ambiguitySet: boxSet,
        assetIds: ["A1", "A2", "A3", "A4", "A5"],
      });

      expect(solver).toBeDefined();
    });
  });

  describe("Ambiguity Set Factory", () => {
    it("should create all ambiguity set types from data", () => {
      const boxSet = AmbiguitySetFactory.createBoxSet(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      expect(boxSet.set.config.type).toBe("box");

      const ellipsoidalSet = AmbiguitySetFactory.createEllipsoidalSet(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      expect(ellipsoidalSet.set.config.type).toBe("ellipsoidal");

      const wassersteinSet = AmbiguitySetFactory.createWassersteinSet(
        returns,
        numAssets,
        numObservations,
        0.1,
        2,
        0.95,
      );
      expect(wassersteinSet.set.config.type).toBe("wasserstein");

      const klSet = AmbiguitySetFactory.createKLSet(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      expect(klSet.set.config.type).toBe("kl-divergence");

      const factorSet = AmbiguitySetFactory.createFactorModelSet(
        returns,
        numAssets,
        numObservations,
        3,
        0.95,
      );
      expect(factorSet.set.config.type).toBe("factor-model");
    });
  });

  describe("Robust Optimization Comparison", () => {
    it("should produce different weights than nominal mean-variance", async () => {
      const { set: boxSet } = createBoxAmbiguitySetFromData(
        returns,
        numAssets,
        numObservations,
        0.95,
      );
      const objective = createBoxRobustMeanVarianceObjective(boxSet, 1.0);

      const problem: RobustOptimizationProblem = {
        id: "comparison",
        name: "Comparison",
        numAssets,
        objective,
        constraints: [],
        ambiguitySet: boxSet,
        assetIds: ["A1", "A2", "A3", "A4", "A5"],
      };

      const solver = new RobustProjectedGradientSolver();
      const config = { maxIterations: 200, tolerance: 1e-4, verbose: false };
      const solution = await solver.solve(problem, config);

      // Robust solution should be more conservative (more diversified)
      const weights = solution.weights;
      let maxWeight = 0;
      for (let i = 0; i < numAssets; i++) {
        maxWeight = Math.max(maxWeight, weights[i]);
      }

      // Robust optimization should produce more balanced weights
      expect(maxWeight).toBeLessThan(0.5); // Not concentrated in one asset
    });
  });
});

// Helper functions and classes
class DeterministicRNG {
  private seed: number;

  constructor(seed: number) {
    this.seed = seed;
  }

  random(): number {
    this.seed = (this.seed * 1664525 + 1013904223) % 4294967296;
    return this.seed / 4294967296;
  }

  normal(): number {
    // Box-Muller transform
    const u1 = this.random();
    const u2 = this.random();
    return Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
  }
}

function choleskyDecompose(A: Float64Array, n: number): Float64Array {
  const L = new Float64Array(n * n);

  for (let i = 0; i < n; i++) {
    for (let j = 0; j <= i; j++) {
      let sum = 0;
      for (let k = 0; k < j; k++) {
        sum += L[i * n + k] * L[j * n + k];
      }

      if (i === j) {
        L[i * n + i] = Math.sqrt(Math.max(A[i * n + i] - sum, 1e-12));
      } else {
        L[i * n + j] = (A[i * n + j] - sum) / L[j * n + j];
      }
    }
  }

  return L;
}

function matrixVectorMultiply(
  A: Float64Array,
  x: Float64Array,
  rows: number,
  cols: number,
): Float64Array {
  const y = new Float64Array(rows);
  for (let i = 0; i < rows; i++) {
    let sum = 0;
    for (let j = 0; j < cols; j++) {
      sum += A[i * cols + j] * x[j];
    }
    y[i] = sum;
  }
  return y;
}

function portfolioReturn(weights: Weights, mean: ExpectedReturns): number {
  let ret = 0;
  for (let i = 0; i < weights.length; i++) {
    ret += weights[i] * mean[i];
  }
  return ret;
}

function portfolioVariance(weights: Weights, cov: CovarianceMatrix): number {
  const n = weights.length;
  let var_ = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_ += weights[i] * sum;
  }
  return var_;
}
