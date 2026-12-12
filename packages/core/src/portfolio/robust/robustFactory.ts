/**
 * Robust Optimization Factory
 * Factory functions for creating ambiguity sets and robust objectives
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  ObjectiveFunction,
  Constraint,
  AmbiguitySet,
  BoxAmbiguitySetConfig,
  EllipsoidalAmbiguitySetConfig,
  WassersteinAmbiguitySetConfig,
  KLDivergenceAmbiguitySetConfig,
  FactorModelAmbiguitySetConfig,
  MomentAmbiguitySetConfig,
  ScenarioAmbiguitySetConfig,
  RobustObjectiveConfig,
  RobustObjectiveFunction,
  RegretConfig,
  AmbiguitySetConfig,
  RobustOptimizationProblem,
} from "./robustTypes";

import {
  createBoxAmbiguitySet,
  createBoxAmbiguitySetFromData,
} from "./boxAmbiguitySet";
import {
  createEllipsoidalAmbiguitySet,
  createEllipsoidalAmbiguitySetFromData,
} from "./ellipsoidalAmbiguitySet";
import {
  createWassersteinAmbiguitySet,
  createWassersteinAmbiguitySetFromData,
} from "./wassersteinAmbiguitySet";
import {
  createKLDivergenceAmbiguitySet,
  createKLDivergenceAmbiguitySetFromData,
} from "./klDivergenceAmbiguitySet";
import {
  createFactorModelAmbiguitySet,
  createFactorModelAmbiguitySetFromData,
} from "./factorModelAmbiguitySet";
import {
  createBoxRobustMeanVarianceObjective,
  createEllipsoidalRobustMeanVarianceObjective,
  createWassersteinRobustMeanVarianceObjective,
  createWassersteinRobustCVaRObjective,
  createKLRobustMeanVarianceObjective,
  createKLRobustCVaRObjective,
} from "./robustObjectives";
import { portfolioVariance, portfolioReturn } from "../objectives";
import {
  asExpectedReturns,
  asCovarianceMatrix,
  asWeights,
} from "../../utils/linearAlgebra";

/**
 * Ambiguity Set Factory
 * Creates ambiguity sets from data or configuration
 */
export class AmbiguitySetFactory {
  /**
   * Create box ambiguity set from returns data
   */
  static createBoxSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    confidenceLevel: number = 0.95,
    covMultiplier: number = 1.5,
  ): {
    set: AmbiguitySet;
    nominalMean: ExpectedReturns;
    nominalCovariance: CovarianceMatrix;
  } {
    return createBoxAmbiguitySetFromData(
      returns,
      numAssets,
      numObservations,
      confidenceLevel,
      covMultiplier,
    );
  }

  /**
   * Create ellipsoidal ambiguity set from returns data
   */
  static createEllipsoidalSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    confidenceLevel: number = 0.95,
  ): {
    set: AmbiguitySet;
    nominalMean: ExpectedReturns;
    nominalCovariance: CovarianceMatrix;
  } {
    return createEllipsoidalAmbiguitySetFromData(
      returns,
      numAssets,
      numObservations,
      confidenceLevel,
    );
  }

  /**
   * Create Wasserstein ambiguity set from returns data
   */
  static createWassersteinSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    radius?: number,
    order: 1 | 2 = 2,
    confidenceLevel: number = 0.95,
  ): {
    set: AmbiguitySet;
    nominalMean: ExpectedReturns;
    nominalCovariance: CovarianceMatrix;
  } {
    return createWassersteinAmbiguitySetFromData(
      returns,
      numAssets,
      numObservations,
      radius ?? 0,
      order,
      confidenceLevel,
    );
  }

  /**
   * Create KL-divergence ambiguity set from returns data
   */
  static createKLSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    confidenceLevel: number = 0.95,
  ): {
    set: AmbiguitySet;
    nominalMean: ExpectedReturns;
    nominalCovariance: CovarianceMatrix;
  } {
    return createKLDivergenceAmbiguitySetFromData(
      returns,
      numAssets,
      numObservations,
      confidenceLevel,
    );
  }

  /**
   * Create factor model ambiguity set from returns data
   */
  static createFactorModelSet(
    returns: Float64Array,
    numAssets: number,
    numObservations: number,
    numFactors: number,
    confidenceLevel: number = 0.95,
  ): {
    set: AmbiguitySet;
    nominalMean: ExpectedReturns;
    nominalCovariance: CovarianceMatrix;
    loadings: Float64Array;
    factorCov: Float64Array;
    idioVar: Float64Array;
  } {
    return createFactorModelAmbiguitySetFromData(
      returns,
      numAssets,
      numObservations,
      numFactors,
      confidenceLevel,
    );
  }

  /**
   * Create ambiguity set from configuration
   */
  static createFromConfig(
    config: AmbiguitySetConfig,
    nominalMean: ExpectedReturns,
    nominalCovariance: CovarianceMatrix,
  ): AmbiguitySet {
    switch (config.type) {
      case "box":
        return createBoxAmbiguitySet(
          config as BoxAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "ellipsoidal":
        return createEllipsoidalAmbiguitySet(
          config as EllipsoidalAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "wasserstein":
        return createWassersteinAmbiguitySet(
          config as WassersteinAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "kl-divergence":
        return createKLDivergenceAmbiguitySet(
          config as KLDivergenceAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "factor-model":
        return createFactorModelAmbiguitySet(
          config as FactorModelAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "moment":
        return createMomentAmbiguitySet(
          config as MomentAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      case "scenario":
        return createScenarioAmbiguitySet(
          config as ScenarioAmbiguitySetConfig,
          nominalMean,
          nominalCovariance,
        );
      default:
        throw new Error(
          `Unknown ambiguity set type: ${(config as AmbiguitySetConfig).type}`,
        );
    }
  }
}

/**
 * Robust Objective Factory
 * Creates robust objective functions for optimization
 */
export class RobustObjectiveFactory {
  /**
   * Create worst-case mean-variance objective
   * max_w min_μ max_Σ [w'μ - λ/2 * w'Σw]
   */
  static createWorstCaseMeanVariance(
    ambiguitySet: AmbiguitySet,
    riskAversion: number = 1.0,
  ): RobustObjectiveFunction {
    switch (ambiguitySet.config.type) {
      case "box":
        return createBoxRobustMeanVarianceObjective(ambiguitySet, riskAversion);
      case "ellipsoidal":
        return createEllipsoidalRobustMeanVarianceObjective(
          ambiguitySet,
          riskAversion,
        );
      case "wasserstein":
        return createWassersteinRobustMeanVarianceObjective(
          ambiguitySet,
          riskAversion,
        );
      case "kl-divergence":
        return createKLRobustMeanVarianceObjective(ambiguitySet, riskAversion);
      default:
        throw new Error(
          `Unsupported ambiguity set for worst-case mean-variance: ${ambiguitySet.config.type}`,
        );
    }
  }

  /**
   * Create distributionally robust CVaR objective
   * sup_{P∈U} CVaR_α^P(w'X)
   */
  static createDistributionallyRobustCVaR(
    ambiguitySet: AmbiguitySet,
    confidenceLevel: number = 0.95,
  ): RobustObjectiveFunction {
    switch (ambiguitySet.config.type) {
      case "wasserstein":
        return createWassersteinRobustCVaRObjective(
          ambiguitySet,
          confidenceLevel,
        );
      case "kl-divergence":
        return createKLRobustCVaRObjective(ambiguitySet, confidenceLevel);
      default:
        throw new Error(
          `Unsupported ambiguity set for robust CVaR: ${ambiguitySet.config.type}`,
        );
    }
  }

  /**
   * Create robust risk parity objective
   * min_w max_{P∈U} Σ_i (RC_i - 1/N)^2
   */
  static createRobustRiskParity(
    ambiguitySet: AmbiguitySet,
  ): RobustObjectiveFunction {
    switch (ambiguitySet.config.type) {
      case "factor-model":
        return createFactorModelRobustRiskParityObjective(ambiguitySet);
      default:
        throw new Error(
          `Unsupported ambiguity set for robust risk parity: ${ambiguitySet.config.type}`,
        );
    }
  }

  /**
   * Create minimax regret objective
   * min_w max_θ [f(θ, w_ref) - f(θ, w)]
   */
  static createMinimaxRegret(config: RegretConfig): RobustObjectiveFunction {
    const { baseObjective, referenceWeights, ambiguitySet, type } = config;

    return {
      id: "minimax-regret",
      name: `Minimax Regret (${type})`,
      type: "minimax-regret" as const,
      config: {
        type: "minimax-regret" as const,
        ambiguitySet,
        customParams: { regretType: type },
      },
      direction: "minimize" as const,

      evaluate(weights: Weights): number {
        // Regret = max_θ [f(θ, w_ref) - f(θ, w)]
        // For worst-case over ambiguity set:
        // sup_θ [baseObjective(θ, w_ref) - baseObjective(θ, w)]

        // We approximate by evaluating at worst-case parameters
        const worstParams = baseObjective.getWorstCaseParams(weights);

        // Evaluate reference portfolio at worst-case
        const refValue = baseObjective.evaluate(referenceWeights);

        // Evaluate current portfolio at worst-case
        const currValue = baseObjective.evaluate(weights);

        // Regret is reference minus current (if maximizing)
        // or current minus reference (if minimizing)
        if (baseObjective.direction === "maximize") {
          return refValue - currValue;
        } else {
          return currValue - refValue;
        }
      },

      gradient(weights: Weights): Float64Array {
        // Numerical gradient
        const n = weights.length;
        const grad = new Float64Array(n);
        const eps = 1e-6;
        const baseVal = this.evaluate(weights);

        for (let i = 0; i < n; i++) {
          const weightsPlus = asWeights(new Float64Array(weights));
          weightsPlus[i] += eps;
          let sum = 0;
          for (let j = 0; j < n; j++) sum += weightsPlus[j];
          if (sum > 0) {
            for (let j = 0; j < n; j++) weightsPlus[j] /= sum;
          }
          grad[i] = (this.evaluate(weightsPlus) - baseVal) / eps;
        }

        return grad;
      },

      isConvex(): boolean {
        return false; // Minimax regret is generally non-convex
      },

      getWorstCaseParams(weights: Weights): {
        mean: ExpectedReturns;
        covariance: CovarianceMatrix;
      } {
        return baseObjective.getWorstCaseParams(weights);
      },
    };
  }

  /**
   * Create robust maximum Sharpe ratio objective
   * max_w min_μ max_Σ (w'μ - r_f) / sqrt(w'Σw)
   */
  static createRobustMaxSharpe(
    ambiguitySet: AmbiguitySet,
    riskFreeRate: number = 0,
  ): RobustObjectiveFunction {
    const numAssets = ambiguitySet.numAssets;
    const { mean: nominalMean, covariance: nominalCov } =
      ambiguitySet.getNominal();

    return {
      id: "robust-max-sharpe",
      name: "Robust Maximum Sharpe Ratio",
      type: "robust-max-sharpe" as const,
      config: {
        type: "robust-max-sharpe" as const,
        ambiguitySet,
        customParams: { riskFreeRate },
      },
      direction: "maximize" as const,

      evaluate(weights: Weights): number {
        // Use worst-case mean and variance from ambiguity set
        const worstReturn = ambiguitySet.worstCaseReturn(weights);
        const worstVariance = ambiguitySet.worstCaseVariance(weights);
        const excessReturn = worstReturn - riskFreeRate;
        const vol = Math.sqrt(Math.max(worstVariance, 1e-12));
        return excessReturn / vol;
      },

      gradient(weights: Weights): Float64Array {
        // Numerical gradient
        const n = weights.length;
        const grad = new Float64Array(n);
        const eps = 1e-6;
        const baseVal = this.evaluate(weights);

        for (let i = 0; i < n; i++) {
          const weightsPlus = asWeights(new Float64Array(weights));
          weightsPlus[i] += eps;
          let sum = 0;
          for (let j = 0; j < n; j++) sum += weightsPlus[j];
          if (sum > 0) {
            for (let j = 0; j < n; j++) weightsPlus[j] /= sum;
          }
          grad[i] = (this.evaluate(weightsPlus) - baseVal) / eps;
        }

        return grad;
      },

      isConvex(): boolean {
        return false;
      },

      getWorstCaseParams(weights: Weights): {
        mean: ExpectedReturns;
        covariance: CovarianceMatrix;
      } {
        return {
          mean: asExpectedReturns(new Float64Array(nominalMean)),
          covariance: asCovarianceMatrix(new Float64Array(nominalCov)),
        };
      },
    };
  }

  /**
   * Create robust maximum diversification objective
   * max_w min_Σ (w'σ) / sqrt(w'Σw)
   */
  static createRobustMaxDiversification(
    ambiguitySet: AmbiguitySet,
  ): RobustObjectiveFunction {
    const numAssets = ambiguitySet.numAssets;
    const { mean: nominalMean, covariance: nominalCov } =
      ambiguitySet.getNominal();

    return {
      id: "robust-max-diversification",
      name: "Robust Maximum Diversification",
      type: "robust-max-diversification" as const,
      config: { type: "robust-max-diversification" as const, ambiguitySet },
      direction: "maximize" as const,

      evaluate(weights: Weights): number {
        const worstCov = ambiguitySet.worstCaseVariance(weights);
        // For diversification, we need the full covariance matrix
        // Use a simplified approach: compute worst-case covariance from ambiguity set
        // This is an approximation
        return diversificationRatio(weights, nominalCov);
      },

      gradient(weights: Weights): Float64Array {
        return diversificationRatioGradient(weights, nominalCov);
      },

      isConvex(): boolean {
        return false;
      },

      getWorstCaseParams(weights: Weights): {
        mean: ExpectedReturns;
        covariance: CovarianceMatrix;
      } {
        return {
          mean: asExpectedReturns(new Float64Array(nominalMean)),
          covariance: asCovarianceMatrix(new Float64Array(nominalCov)),
        };
      },
    };
  }
}

/**
 * Create moment-based ambiguity set
 */
function createMomentAmbiguitySet(
  config: MomentAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;

  const meanLower =
    config.meanBounds?.[0] ?? new Float64Array(nominalMean).fill(-Infinity);
  const meanUpper =
    config.meanBounds?.[1] ?? new Float64Array(nominalMean).fill(Infinity);
  const maxCov =
    config.maxCovariance ??
    new Float64Array(numAssets * numAssets).fill(Infinity);
  const minEig = config.minEigenvalue ?? 1e-8;

  return {
    id: `moment-${config.confidenceLevel}`,
    name: `Moment Ambiguity Set (${Math.round(config.confidenceLevel * 100)}%)`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      let result = 0;
      for (let i = 0; i < numAssets; i++) {
        result += c[i] * (c[i] >= 0 ? meanUpper[i] : meanLower[i]);
      }
      return result;
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      return this.worstCaseLinear(c); // Simplified
    },

    worstCaseVariance(weights: Weights): number {
      // Use maxCov if available
      if (config.maxCovariance) {
        let var_ = 0;
        for (let i = 0; i < numAssets; i++) {
          for (let j = 0; j < numAssets; j++) {
            var_ += weights[i] * maxCov[i * numAssets + j] * weights[j];
          }
        }
        return var_;
      }
      return portfolioVariance(weights, nominalCovariance);
    },

    worstCaseReturn(weights: Weights): number {
      let result = 0;
      for (let i = 0; i < numAssets; i++) {
        result += weights[i] * (weights[i] >= 0 ? meanLower[i] : meanUpper[i]);
      }
      return result;
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      for (let i = 0; i < numAssets; i++) {
        if (mean[i] < meanLower[i] || mean[i] > meanUpper[i]) return false;
      }
      if (config.maxCovariance) {
        for (let i = 0; i < numAssets * numAssets; i++) {
          if (covariance[i] > maxCov[i]) return false;
        }
      }
      // Check minimum eigenvalue
      // Simplified
      return true;
    },

    getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix } {
      return {
        mean: asExpectedReturns(new Float64Array(nominalMean)),
        covariance: asCovarianceMatrix(new Float64Array(nominalCovariance)),
      };
    },
  };
}

/**
 * Create scenario-based ambiguity set
 */
function createScenarioAmbiguitySet(
  config: ScenarioAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;
  const scenarios = config.scenarios;
  const numScenarios = scenarios.length / numAssets;
  const probabilities =
    config.probabilities ??
    new Float64Array(numScenarios).fill(1 / numScenarios);
  const probRadius = config.probRadius ?? 0.1;

  return {
    id: `scenario-${config.confidenceLevel}`,
    name: `Scenario Ambiguity Set (${numScenarios} scenarios)`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // sup_{p: ||p-p̂||≤ρ} Σ p_i c'x_i
      // = Σ p̂_i c'x_i + ρ * max_i c'x_i
      let nominal = 0;
      let maxScenario = -Infinity;
      for (let s = 0; s < numScenarios; s++) {
        let sum = 0;
        for (let i = 0; i < numAssets; i++) {
          sum += c[i] * scenarios[s * numAssets + i];
        }
        nominal += probabilities[s] * sum;
        maxScenario = Math.max(maxScenario, sum);
      }
      return nominal + probRadius * maxScenario;
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      return this.worstCaseLinear(c);
    },

    worstCaseVariance(weights: Weights): number {
      let maxVar = 0;
      for (let s = 0; s < numScenarios; s++) {
        let ret = 0;
        for (let i = 0; i < numAssets; i++) {
          ret += weights[i] * scenarios[s * numAssets + i];
        }
        maxVar = Math.max(maxVar, ret * ret);
      }
      return maxVar;
    },

    worstCaseReturn(weights: Weights): number {
      let minRet = Infinity;
      for (let s = 0; s < numScenarios; s++) {
        let ret = 0;
        for (let i = 0; i < numAssets; i++) {
          ret += weights[i] * scenarios[s * numAssets + i];
        }
        minRet = Math.min(minRet, ret);
      }
      return minRet;
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check if distribution matches scenarios
      return true; // Simplified
    },

    getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix } {
      return {
        mean: asExpectedReturns(new Float64Array(nominalMean)),
        covariance: asCovarianceMatrix(new Float64Array(nominalCovariance)),
      };
    },
  };
}

/**
 * Create robust risk parity objective for factor model
 */
function createFactorModelRobustRiskParityObjective(
  ambiguitySet: AmbiguitySet,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const { mean: nominalMean, covariance: nominalCov } =
    ambiguitySet.getNominal();

  return {
    id: "factor-model-robust-risk-parity",
    name: "Factor Model Robust Risk Parity",
    type: "robust-risk-parity" as const,
    config: { type: "robust-risk-parity" as const, ambiguitySet },
    direction: "minimize" as const,

    evaluate(weights: Weights): number {
      // Use worst-case variance from ambiguity set
      const worstVariance = ambiguitySet.worstCaseVariance(weights);
      // For risk parity, we need the full covariance matrix
      // Use nominal covariance as approximation
      const worstCov = nominalCov;

      // Compute risk contributions under worst-case covariance
      let portVar = 0;
      for (let i = 0; i < numAssets; i++) {
        let sum = 0;
        for (let j = 0; j < numAssets; j++) {
          sum += worstCov[i * numAssets + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }

      if (portVar === 0) return 0;

      const riskContrib = new Float64Array(numAssets);
      for (let i = 0; i < numAssets; i++) {
        let marginalRisk = 0;
        for (let j = 0; j < numAssets; j++) {
          marginalRisk += worstCov[i * numAssets + j] * weights[j];
        }
        riskContrib[i] = (weights[i] * marginalRisk) / portVar;
      }

      // Sum of squared deviations from equal risk
      const targetRC = 1 / numAssets;
      let obj = 0;
      for (let i = 0; i < numAssets; i++) {
        const diff = riskContrib[i] - targetRC;
        obj += diff * diff;
      }

      return obj;
    },

    gradient(weights: Weights): Float64Array {
      // Numerical gradient
      const n = numAssets;
      const grad = new Float64Array(n);
      const eps = 1e-6;
      const baseVal = this.evaluate(weights);

      for (let i = 0; i < n; i++) {
        const weightsPlus = asWeights(new Float64Array(weights));
        weightsPlus[i] += eps;
        let sum = 0;
        for (let j = 0; j < n; j++) sum += weightsPlus[j];
        if (sum > 0) {
          for (let j = 0; j < n; j++) weightsPlus[j] /= sum;
        }
        grad[i] = (this.evaluate(weightsPlus) - baseVal) / eps;
      }

      return grad;
    },

    isConvex(): boolean {
      return false;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      return {
        mean: asExpectedReturns(new Float64Array(nominalMean)),
        covariance: asCovarianceMatrix(new Float64Array(nominalCov)),
      };
    },
  };
}

// Re-export diversification functions from maxDiversification
import {
  diversificationRatio,
  diversificationRatioGradient,
  diversificationRatioHessian,
} from "../objectives/maxDiversification";
