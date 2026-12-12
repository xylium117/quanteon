/**
 * Robust Objective Functions
 * Implementation of robust portfolio optimization objectives
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  RobustObjectiveFunction,
  AmbiguitySet,
} from "./robustTypes";

import { portfolioVariance, portfolioReturn } from "../objectives";
import {
  diversificationRatio,
  diversificationRatioGradient,
  diversificationRatioHessian,
} from "../objectives/maxDiversification";
import {
  asExpectedReturns,
  asCovarianceMatrix,
} from "../../utils/linearAlgebra";

/**
 * Box-robust mean-variance objective
 * max_w [ min_μ w'μ - λ/2 * max_Σ w'Σw ]
 */
export function createBoxRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config;

  return {
    id: "box-robust-mean-variance",
    name: "Box-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      const worstReturn = ambiguitySet.worstCaseReturn(weights);
      const worstVariance = ambiguitySet.worstCaseVariance(weights);
      return worstReturn - 0.5 * riskAversion * worstVariance;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);
      const { mean: nominalMean, covariance: nominalCov } =
        ambiguitySet.getNominal();
      const boxConfig = config as any;

      // Gradient of worst-case return
      // inf_μ w'μ = Σ w_i * (w_i >= 0 ? μ_lower_i : μ_upper_i)
      for (let i = 0; i < n; i++) {
        const w = weights[i];
        if (w > 0) {
          grad[i] = boxConfig.meanBounds
            ? boxConfig.meanBounds[0][i]
            : nominalMean[i];
        } else if (w < 0) {
          grad[i] = boxConfig.meanBounds
            ? boxConfig.meanBounds[1][i]
            : nominalMean[i];
        } else {
          grad[i] = nominalMean[i];
        }
      }

      // Gradient of worst-case variance: -λ * ∂/∂w max_Σ w'Σw
      // For box uncertainty, worst-case Σ uses bounds based on sign(w_i * w_j)
      const covMultiplier = boxConfig.covMultiplier ?? 1.0;
      const corrBounds = boxConfig.correlationBounds ?? [-0.99, 0.99];

      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          const cov_val = nominalCov[i * n + j];
          const std_i = Math.sqrt(Math.max(nominalCov[i * n + i], 1e-12));
          const std_j = Math.sqrt(Math.max(nominalCov[j * n + j], 1e-12));
          const corr = cov_val / (std_i * std_j);

          // Worst-case correlation based on weight signs
          let worstCorr = corr;
          if (weights[i] * weights[j] >= 0) {
            worstCorr = Math.min(corrBounds[1], Math.max(corr, 0));
          } else {
            worstCorr = Math.max(corrBounds[0], Math.min(corr, 0));
          }

          let worstCov = worstCorr * std_i * std_j;
          if (i === j) {
            worstCov = cov_val * covMultiplier;
          }

          sum += worstCov * weights[j];
        }
        grad[i] -= riskAversion * sum;
      }

      return grad;
    },

    isConvex(): boolean {
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      const n = numAssets;
      const { mean: nominalMean, covariance: nominalCov } =
        ambiguitySet.getNominal();
      const boxConfig = config as any;

      const worstMean = new Float64Array(n);
      const worstCov = new Float64Array(n * n);
      const covMultiplier = boxConfig.covMultiplier ?? 1.0;
      const corrBounds = boxConfig.correlationBounds ?? [-0.99, 0.99];

      // Worst-case mean
      for (let i = 0; i < n; i++) {
        worstMean[i] =
          weights[i] >= 0
            ? (boxConfig.meanBounds?.[0] ?? nominalMean)[i]
            : (boxConfig.meanBounds?.[1] ?? nominalMean)[i];
      }

      // Worst-case covariance
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          const cov_val = nominalCov[idx];
          const std_i = Math.sqrt(Math.max(nominalCov[i * n + i], 1e-12));
          const std_j = Math.sqrt(Math.max(nominalCov[j * n + j], 1e-12));
          const corr = cov_val / (std_i * std_j);

          let worstCorr = corr;
          if (weights[i] * weights[j] >= 0) {
            worstCorr = Math.min(corrBounds[1], Math.max(corr, 0));
          } else {
            worstCorr = Math.max(corrBounds[0], Math.min(corr, 0));
          }

          if (i === j) {
            worstCov[idx] = cov_val * covMultiplier;
          } else {
            worstCov[idx] = worstCorr * std_i * std_j;
          }
        }
      }

      return {
        mean: asExpectedReturns(worstMean),
        covariance: asCovarianceMatrix(worstCov),
      };
    },
  };
}

/**
 * Ellipsoidal-robust mean-variance objective
 * max_w [ w'μ̂ - ρ_μ * sqrt(w'Ω_μ w) - λ/2 * (w'Σ̂w + ρ_Σ * sqrt(w'Ω_Σ w)) ]
 */
export function createEllipsoidalRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config;
  const { mean: nominalMean, covariance: nominalCov } =
    ambiguitySet.getNominal();
  const meanShapeMatrix =
    (config as any).meanShapeMatrix ?? createIdentityMatrix(numAssets);
  const meanRadius = (config as any).meanRadius;
  const covRadius = (config as any).covRadius ?? meanRadius;

  return {
    id: "ellipsoidal-robust-mean-variance",
    name: "Ellipsoidal-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      // Worst-case mean: w'μ̂ - ρ_μ * sqrt(w'Ω_μ w)
      const nominalReturn = dotProduct(weights, nominalMean);
      const omegaW = matrixVectorMultiply(
        meanShapeMatrix,
        weights,
        numAssets,
        numAssets,
      );
      const meanUncertainty =
        meanRadius * Math.sqrt(dotProduct(weights, omegaW));

      // Worst-case variance: w'Σ̂w + ρ_Σ * sqrt(w'Ω_Σ w)
      const nominalVar = quadraticForm(weights, nominalCov, numAssets);
      const wNorm2 = dotProduct(weights, weights);
      const omegaNorm = estimateMaxEigenvalue(meanShapeMatrix, numAssets);
      const varUncertainty = covRadius * wNorm2 * Math.sqrt(omegaNorm);

      return (
        nominalReturn -
        meanUncertainty -
        0.5 * riskAversion * (nominalVar + varUncertainty)
      );
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      // Gradient of nominal return: μ̂
      for (let i = 0; i < n; i++) {
        grad[i] = nominalMean[i];
      }

      // Gradient of -ρ_μ * sqrt(w'Ω_μ w)
      const omegaW = matrixVectorMultiply(meanShapeMatrix, weights, n, n);
      const sqrtTerm = Math.sqrt(dotProduct(weights, omegaW));

      if (sqrtTerm > 1e-12) {
        for (let i = 0; i < n; i++) {
          grad[i] -= (meanRadius * omegaW[i]) / sqrtTerm;
        }
      }

      // Gradient of -λ/2 * w'Σ̂w = -λ * Σ̂w
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += nominalCov[i * n + j] * weights[j];
        }
        grad[i] -= riskAversion * sum;
      }

      // Gradient of -λ/2 * ρ_Σ * wNorm2 * sqrt(||Ω_Σ||)
      const omegaNorm = estimateMaxEigenvalue(meanShapeMatrix, n);
      const varScale = riskAversion * covRadius * Math.sqrt(omegaNorm);

      for (let i = 0; i < n; i++) {
        grad[i] -= varScale * weights[i];
      }

      return grad;
    },

    isConvex(): boolean {
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      const n = numAssets;
      const { mean: nominalMean, covariance: nominalCov } =
        ambiguitySet.getNominal();
      const meanRadius = (config as any).meanRadius;
      const covRadius = (config as any).covRadius ?? meanRadius;

      // Worst-case mean: μ̂ - ρ_μ * Ω_μ w / sqrt(w'Ω_μ w)
      const omegaW = matrixVectorMultiply(meanShapeMatrix, weights, n, n);
      const sqrtTerm = Math.sqrt(dotProduct(weights, omegaW));

      const worstMean = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        worstMean[i] = nominalMean[i];
        if (sqrtTerm > 1e-12) {
          worstMean[i] -= (meanRadius * omegaW[i]) / sqrtTerm;
        }
      }

      // Worst-case covariance (approximate): Σ̂ + ρ_Σ * sqrt(||Ω_Σ||) * I
      const omegaNorm = estimateMaxEigenvalue(meanShapeMatrix, n);
      const scale = covRadius * Math.sqrt(omegaNorm);

      const worstCov = new Float64Array(n * n);
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          worstCov[i * n + j] = nominalCov[i * n + j];
          if (i === j) {
            worstCov[i * n + i] += scale;
          }
        }
      }

      return {
        mean: asExpectedReturns(worstMean),
        covariance: asCovarianceMatrix(worstCov),
      };
    },
  };
}

/**
 * Wasserstein-robust mean-variance objective
 */
export function createWassersteinRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config =
    ambiguitySet.config as import("./robustTypes").WassersteinAmbiguitySetConfig;
  const radius = config.radius;
  const order = config.order;
  const scenarios = config.referenceScenarios;
  const numScenarios = scenarios ? scenarios.length / numAssets : 0;
  const { mean: nominalMean, covariance: nominalCov } =
    ambiguitySet.getNominal();

  return {
    id: "wasserstein-robust-mean-variance",
    name: "Wasserstein-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      // Worst-case mean
      const worstMean = ambiguitySet.worstCaseReturn(weights);

      // Worst-case variance (conservative approximation)
      let worstVar: number;
      if (numScenarios > 0) {
        let maxPortfolioReturn = -Infinity;
        let minPortfolioReturn = Infinity;
        for (let i = 0; i < numScenarios; i++) {
          let ret = 0;
          for (let j = 0; j < numAssets; j++) {
            ret += weights[j] * scenarios![i * numAssets + j];
          }
          maxPortfolioReturn = Math.max(maxPortfolioReturn, ret);
          minPortfolioReturn = Math.min(minPortfolioReturn, ret);
        }
        const range = maxPortfolioReturn - minPortfolioReturn;
        worstVar =
          portfolioVariance(weights, nominalCov) + radius * range * range;
      } else {
        worstVar = portfolioVariance(weights, nominalCov) * (1 + radius);
      }

      return worstMean - 0.5 * riskAversion * worstVar;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      // Gradient of worst-case mean
      if (order === 1) {
        // Subgradient of -ε||w||_∞
        let maxIdx = 0;
        let maxVal = Math.abs(weights[0]);
        for (let j = 1; j < n; j++) {
          const absW = Math.abs(weights[j]);
          if (absW > maxVal) {
            maxVal = absW;
            maxIdx = j;
          }
        }
        for (let j = 0; j < n; j++) {
          grad[j] = nominalMean[j];
          if (j === maxIdx) {
            grad[j] -= radius * (weights[j] >= 0 ? 1 : -1);
          }
        }
      } else {
        // Gradient of -ε||w||_2
        const wNorm = Math.sqrt(dotProduct(weights, weights));
        for (let j = 0; j < n; j++) {
          grad[j] = nominalMean[j];
          if (wNorm > 1e-12) {
            grad[j] -= (radius * weights[j]) / wNorm;
          }
        }
      }

      // Gradient of -λ/2 * worstVar
      const varGrad = varianceGradient(weights, nominalCov);
      for (let j = 0; j < n; j++) {
        grad[j] -= riskAversion * varGrad[j];
      }

      return grad;
    },

    isConvex(): boolean {
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      return ambiguitySet.getNominal();
    },
  };
}

/**
 * Wasserstein-robust CVaR objective
 */
export function createWassersteinRobustCVaRObjective(
  ambiguitySet: AmbiguitySet,
  confidenceLevel: number = 0.95,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config =
    ambiguitySet.config as import("./robustTypes").WassersteinAmbiguitySetConfig;
  const alpha = 1 - confidenceLevel;
  const radius = config.radius;
  const order = config.order;
  const scenarios = config.referenceScenarios;
  const numScenarios = scenarios ? scenarios.length / numAssets : 0;

  return {
    id: "wasserstein-robust-cvar",
    name: `Wasserstein-Robust CVaR (${Math.round(confidenceLevel * 100)}%)`,
    type: "worst-case-cvar" as const,
    config: { type: "worst-case-cvar" as const, ambiguitySet, confidenceLevel },
    direction: "minimize" as const,

    evaluate(weights: Weights): number {
      if (numScenarios === 0) {
        return nominalCVaR(
          weights,
          ambiguitySet.getNominal().mean,
          ambiguitySet.getNominal().covariance,
          confidenceLevel,
        );
      }

      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let i = 0; i < numScenarios; i++) {
        let ret = 0;
        for (let j = 0; j < numAssets; j++) {
          ret += weights[j] * scenarios![i * numAssets + j];
        }
        portfolioReturns[i] = ret;
      }

      // Sort returns
      const sortedReturns = new Float64Array(portfolioReturns);
      sortedReturns.sort((a, b) => a - b);

      // Empirical CVaR
      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      let cvar = 0;
      for (let i = 0; i < numTail; i++) {
        cvar += sortedReturns[i];
      }
      cvar = -cvar / numTail;

      // Add Wasserstein robustness term
      const wNorm =
        order === 1
          ? Math.max(...Array.from(weights).map((w) => Math.abs(w)))
          : Math.sqrt(dotProduct(weights, weights));

      const penalty = (radius * wNorm) / alpha;

      return cvar + penalty;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      if (numScenarios === 0) {
        return nominalCVaRGradient(
          weights,
          ambiguitySet.getNominal().mean,
          ambiguitySet.getNominal().covariance,
          confidenceLevel,
        );
      }

      // Compute portfolio returns for each scenario
      const portfolioReturns = new Float64Array(numScenarios);
      for (let i = 0; i < numScenarios; i++) {
        let ret = 0;
        for (let j = 0; j < n; j++) {
          ret += weights[j] * scenarios![i * n + j];
        }
        portfolioReturns[i] = ret;
      }

      // Find worst scenarios
      const indices = Array.from({ length: numScenarios }, (_, i) => i);
      indices.sort((a, b) => portfolioReturns[a] - portfolioReturns[b]);

      const numTail = Math.max(1, Math.floor(alpha * numScenarios));
      const tailIndices = indices.slice(0, numTail);

      // Gradient of empirical CVaR: average of scenario returns for tail
      for (let j = 0; j < n; j++) {
        let sum = 0;
        for (const i of tailIndices) {
          sum += scenarios![i * n + j];
        }
        grad[j] = -sum / numTail;
      }

      // Gradient of Wasserstein penalty
      if (order === 1) {
        // L∞ norm subgradient
        let maxIdx = 0;
        let maxVal = Math.abs(weights[0]);
        for (let j = 1; j < n; j++) {
          const absW = Math.abs(weights[j]);
          if (absW > maxVal) {
            maxVal = absW;
            maxIdx = j;
          }
        }
        grad[maxIdx] += (radius / alpha) * (weights[maxIdx] >= 0 ? 1 : -1);
      } else {
        // L2 norm gradient: w / ||w||
        const wNorm = Math.sqrt(dotProduct(weights, weights));
        if (wNorm > 1e-12) {
          for (let j = 0; j < n; j++) {
            grad[j] += ((radius / alpha) * weights[j]) / wNorm;
          }
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return true; // CVaR is convex, penalty is convex
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      return ambiguitySet.getNominal();
    },
  };
}

/**
 * KL-divergence robust mean-variance objective
 */
export function createKLRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config =
    ambiguitySet.config as import("./robustTypes").KLDivergenceAmbiguitySetConfig;
  const radius = config.radius;
  const { mean: refMean, covariance: refCov } = ambiguitySet.getNominal();

  return {
    id: "kl-robust-mean-variance",
    name: "KL-Robust Mean-Variance",
    type: "worst-case-mean-variance" as const,
    config: {
      type: "worst-case-mean-variance" as const,
      ambiguitySet,
      riskAversion,
    },
    direction: "maximize" as const,

    evaluate(weights: Weights): number {
      const nominalReturn = dotProduct(weights, refMean);
      const nominalVar = quadraticForm(weights, refCov, numAssets);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      // Worst-case mean
      const worstMean = nominalReturn - Math.sqrt(2 * radius * nominalVar);

      // Worst-case variance
      const worstVar = nominalVar * (1 + (2 * radius) / numAssets);

      return worstMean - 0.5 * riskAversion * worstVar;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      const nominalReturn = dotProduct(weights, refMean);
      const nominalVar = quadraticForm(weights, refCov, n);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      // Gradient of nominal return: μ̂
      for (let i = 0; i < n; i++) {
        grad[i] = refMean[i];
      }

      // Gradient of -sqrt(2η w'Σ̂w)
      const sqrtTerm = Math.sqrt(2 * radius * nominalVar);
      if (sqrtTerm > 1e-12) {
        const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
        const scale = radius / sqrtTerm;
        for (let i = 0; i < n; i++) {
          grad[i] -= scale * sigmaW[i];
        }
      }

      // Gradient of -λ/2 * w'Σ̂w * (1 + 2η/n)
      const varScale = riskAversion * (1 + (2 * radius) / n);
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += refCov[i * n + j] * weights[j];
        }
        grad[i] -= varScale * sum;
      }

      return grad;
    },

    isConvex(): boolean {
      return riskAversion > 0;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      const n = numAssets;
      const { mean: refMean, covariance: refCov } = ambiguitySet.getNominal();

      const nominalVar = quadraticForm(weights, refCov, n);
      const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
      const sqrtTerm = Math.sqrt(2 * radius * nominalVar);

      const worstMean = new Float64Array(refMean);
      if (sqrtTerm > 1e-12) {
        const scale = sqrtTerm / nominalVar;
        for (let i = 0; i < n; i++) {
          worstMean[i] -= scale * sigmaW[i];
        }
      }

      const worstCov = new Float64Array(n * n);
      const volScale = 1 + (2 * radius) / n;
      for (let i = 0; i < n * n; i++) {
        worstCov[i] = refCov[i] * volScale;
      }

      return {
        mean: asExpectedReturns(worstMean),
        covariance: asCovarianceMatrix(worstCov),
      };
    },
  };
}

/**
 * KL-divergence robust CVaR objective
 */
export function createKLRobustCVaRObjective(
  ambiguitySet: AmbiguitySet,
  confidenceLevel: number = 0.95,
): RobustObjectiveFunction {
  const numAssets = ambiguitySet.numAssets;
  const config =
    ambiguitySet.config as import("./robustTypes").KLDivergenceAmbiguitySetConfig;
  const radius = config.radius;
  const alpha = 1 - confidenceLevel;
  const { mean: refMean, covariance: refCov } = ambiguitySet.getNominal();

  return {
    id: "kl-robust-cvar",
    name: `KL-Robust CVaR (${Math.round(confidenceLevel * 100)}%)`,
    type: "worst-case-cvar" as const,
    config: { type: "worst-case-cvar" as const, ambiguitySet, confidenceLevel },
    direction: "minimize" as const,

    evaluate(weights: Weights): number {
      // For Gaussian with KL ambiguity, worst-case CVaR
      const nominalReturn = dotProduct(weights, refMean);
      const nominalVar = quadraticForm(weights, refCov, numAssets);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      // Worst-case parameters
      const worstMean = nominalReturn - Math.sqrt(2 * radius * nominalVar);
      const worstVol = nominalVol * Math.sqrt(1 + (2 * radius) / numAssets);

      // CVaR under worst-case Gaussian
      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);

      return -worstMean + (worstVol * phi_z) / alpha;
    },

    gradient(weights: Weights): Float64Array {
      const n = numAssets;
      const grad = new Float64Array(n);

      const nominalReturn = dotProduct(weights, refMean);
      const nominalVar = quadraticForm(weights, refCov, n);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      const z_alpha = inverseNormalCDF(alpha);
      const phi_z = normalPDF(z_alpha);

      // ∂/∂w [-μ_w + σ_w * φ(z)/α]
      // where μ_w = w'μ̂ - sqrt(2η w'Σ̂w)
      //       σ_w = sqrt(w'Σ̂w * (1 + 2η/n))

      // Gradient of -μ_w
      for (let i = 0; i < n; i++) {
        grad[i] = -refMean[i];
      }

      // Gradient of sqrt(2η w'Σ̂w)
      const sqrtTerm = Math.sqrt(2 * radius * nominalVar);
      if (sqrtTerm > 1e-12) {
        const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
        const scale = radius / sqrtTerm;
        for (let i = 0; i < n; i++) {
          grad[i] += scale * sigmaW[i];
        }
      }

      // Gradient of σ_w * φ/α
      const volScale = (Math.sqrt(1 + (2 * radius) / n) * phi_z) / alpha;
      if (nominalVol > 1e-12) {
        const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
        for (let i = 0; i < n; i++) {
          grad[i] += (volScale * sigmaW[i]) / nominalVol;
        }
      }

      return grad;
    },

    isConvex(): boolean {
      return true;
    },

    getWorstCaseParams(weights: Weights): {
      mean: ExpectedReturns;
      covariance: CovarianceMatrix;
    } {
      return ambiguitySet.getNominal();
    },
  };
}

// ============================================================================
// Utility Functions
// ============================================================================

function createIdentityMatrix(n: number): Float64Array {
  const I = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    I[i * n + i] = 1;
  }
  return I;
}

function dotProduct(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    sum += a[i] * b[i];
  }
  return sum;
}

function matrixVectorMultiply(
  A: Float64Array,
  x: Float64Array,
  rows: number,
  cols: number,
): Float64Array {
  const result = new Float64Array(rows);
  for (let i = 0; i < rows; i++) {
    let sum = 0;
    for (let j = 0; j < cols; j++) {
      sum += A[i * cols + j] * x[j];
    }
    result[i] = sum;
  }
  return result;
}

function quadraticForm(x: Float64Array, A: Float64Array, n: number): number {
  let result = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += A[i * n + j] * x[j];
    }
    result += x[i] * sum;
  }
  return result;
}

function estimateMaxEigenvalue(A: Float64Array, n: number): number {
  // Power iteration for max eigenvalue
  const x = new Float64Array(n);
  for (let i = 0; i < n; i++) x[i] = 1 / Math.sqrt(n);

  for (let iter = 0; iter < 20; iter++) {
    const Ax = matrixVectorMultiply(A, x, n, n);
    let norm = 0;
    for (let i = 0; i < n; i++) norm += Ax[i] * Ax[i];
    norm = Math.sqrt(norm);

    for (let i = 0; i < n; i++) x[i] = Ax[i] / norm;
  }

  const Ax = matrixVectorMultiply(A, x, n, n);
  let lambda = 0;
  for (let i = 0; i < n; i++) lambda += x[i] * Ax[i];

  return Math.max(lambda, 1e-8);
}

function varianceGradient(
  weights: Weights,
  cov: CovarianceMatrix,
): Float64Array {
  const n = weights.length;
  const grad = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    grad[i] = 2 * sum;
  }
  return grad;
}

function nominalCVaR(
  weights: Weights,
  mean: ExpectedReturns,
  cov: CovarianceMatrix,
  confidenceLevel: number,
): number {
  const alpha = 1 - confidenceLevel;
  const n = weights.length;
  let mu_p = 0;
  for (let i = 0; i < n; i++) {
    mu_p += weights[i] * mean[i];
  }
  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));
  const z_alpha = inverseNormalCDF(alpha);
  const phi_z = normalPDF(z_alpha);
  return -mu_p + (sigma_p * phi_z) / alpha;
}

function nominalCVaRGradient(
  weights: Weights,
  mean: ExpectedReturns,
  cov: CovarianceMatrix,
  confidenceLevel: number,
): Float64Array {
  const alpha = 1 - confidenceLevel;
  const n = weights.length;
  const grad = new Float64Array(n);

  let mu_p = 0;
  for (let i = 0; i < n; i++) {
    mu_p += weights[i] * mean[i];
  }

  let var_p = 0;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += cov[i * n + j] * weights[j];
    }
    var_p += weights[i] * sum;
  }
  const sigma_p = Math.sqrt(Math.max(var_p, 1e-12));

  const z_alpha = inverseNormalCDF(alpha);
  const phi_z = normalPDF(z_alpha);
  const cvar_coeff = phi_z / (alpha * sigma_p);

  for (let i = 0; i < n; i++) {
    let sigma_grad = 0;
    for (let j = 0; j < n; j++) {
      sigma_grad += cov[i * n + j] * weights[j];
    }
    grad[i] = -mean[i] + cvar_coeff * sigma_grad;
  }

  return grad;
}

function inverseNormalCDF(p: number): number {
  if (p <= 0) return -Infinity;
  if (p >= 1) return Infinity;

  const a1 = -39.6968302866538;
  const a2 = 220.946098424521;
  const a3 = -275.928510446969;
  const a4 = 138.357751867269;
  const a5 = -30.6647980661472;
  const a6 = 2.50662827745924;

  const b1 = -54.4760987982241;
  const b2 = 161.585836858041;
  const b3 = -155.698979859887;
  const b4 = 66.8013118877197;
  const b5 = -13.2806815528857;

  const c1 = -0.00778489400243029;
  const c2 = -0.322396458041136;
  const c3 = -2.40075827716184;
  const c4 = -2.54973253934373;
  const c5 = 4.37466414146497;
  const c6 = 2.93816398269878;

  const d1 = 0.00778469570904146;
  const d2 = 0.32246712907004;
  const d3 = 2.445134137143;
  const d4 = 3.75440866190742;

  let q = p - 0.5;
  let r: number;

  if (Math.abs(q) <= 0.425) {
    r = q * q;
    return (
      (q * (((((a1 * r + a2) * r + a3) * r + a4) * r + a5) * r + a6)) /
      (((((b1 * r + b2) * r + b3) * r + b4) * r + b5) * r + 1)
    );
  } else {
    r = q > 0 ? 1 - p : p;
    r = Math.sqrt(-Math.log(r));
    if (r <= 5) {
      r -= 1.6;
      return (
        (((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
        ((((d1 * r + d2) * r + d3) * r + d4) * r + 1)
      );
    } else {
      r -= 5;
      return q > 0
        ? (((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
            ((((d1 * r + d2) * r + d3) * r + d4) * r + 1)
        : -(((((c1 * r + c2) * r + c3) * r + c4) * r + c5) * r + c6) /
            ((((d1 * r + d2) * r + d3) * r + d4) * r + 1);
    }
  }
}

function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}
