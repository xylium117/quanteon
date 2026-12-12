/**
 * KL-Divergence Ambiguity Set Implementation
 * Distributionally robust optimization using KL-divergence ball
 *
 * KL-divergence ball: U = { P : D_KL(P || P̂) ≤ η }
 * where P̂ is the nominal distribution
 *
 * For Gaussian distributions: D_KL(N(μ,Σ) || N(μ̂,Σ̂)) = 0.5 * [tr(Σ̂⁻¹Σ) + (μ-μ̂)'Σ̂⁻¹(μ-μ̂) - n + log(det(Σ̂)/det(Σ))]
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  KLDivergenceAmbiguitySetConfig,
  AmbiguitySet,
} from "./robustTypes";

import {
  choleskyDecompose,
  choleskySolve,
  logDeterminant,
  matrixVectorMultiply,
  matrixMultiply,
  invertMatrix,
  dotProduct,
  quadraticForm,
  chiSquaredQuantile,
  absVal,
  estimateMatrixNorm,
  inverseNormalCDF,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";

// Standard normal PDF
function normalPDF(x: number): number {
  return Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI);
}

/**
 * Create a KL-divergence ambiguity set from configuration
 */
export function createKLDivergenceAmbiguitySet(
  config: KLDivergenceAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;
  const radius = config.radius;

  // Reference distribution parameters
  const referenceMean = config.referenceMean ?? new Float64Array(nominalMean);
  const referenceCov =
    config.referenceCovariance ?? new Float64Array(nominalCovariance);

  // Pre-compute reference covariance inverse and Cholesky
  const refCovChol = choleskyDecompose(referenceCov, numAssets);
  const refCovInv = invertMatrix(refCovChol, numAssets);
  const refLogDet = logDeterminant(refCovChol, numAssets);

  return {
    id: `kl-divergence-${radius}`,
    name: `KL-Divergence Ambiguity Set (η=${radius})`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // sup_{P: D_KL(P||P̂)≤η} E_P[c'X]
      // For Gaussian with fixed covariance: sup_μ c'μ s.t. (μ-μ̂)'Σ̂⁻¹(μ-μ̂) ≤ 2η
      // = c'μ̂ + sqrt(2η * c'Σ̂c)

      const nominalTerm = dotProduct(c, referenceMean);
      const sigmaC = matrixVectorMultiply(
        referenceCov,
        c,
        numAssets,
        numAssets,
      );
      const sqrtTerm = Math.sqrt(2 * radius * dotProduct(c, sigmaC));
      return nominalTerm + sqrtTerm;
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      // sup_{P: D_KL≤η} E_P[X'QX + c'X]
      // This is complex; use dual formulation

      // For Gaussian, the worst-case quadratic can be bounded using
      // the fact that D_KL constraint implies bounds on mean and covariance

      // Worst-case mean contribution
      const linearPart = this.worstCaseLinear(c);

      // Worst-case quadratic contribution
      // sup_{Σ: D_KL≤η} tr(QΣ) + (μ-μ̂)'Q(μ-μ̂)
      // Using dual: inf_{λ>0} { λη + λ log det(I + Q/λ) + tr(QΣ̂) + ... }
      // Simplified: use trace bound

      let traceTerm = 0;
      for (let i = 0; i < numAssets; i++) {
        traceTerm += Q[i * numAssets + i] * referenceCov[i * numAssets + i];
      }

      // Add penalty based on radius
      const qNorm = estimateMatrixNorm(Q, numAssets);
      return linearPart + traceTerm + radius * qNorm;
    },

    worstCaseVariance(weights: Weights): number {
      // sup_{P: D_KL(P||P̂)≤η} Var_P(w'X)
      // For Gaussian: w'Σw with Σ uncertain
      //
      // D_KL(N(μ,Σ)||N(μ̂,Σ̂)) = 0.5[tr(Σ̂⁻¹Σ) + (μ-μ̂)'Σ̂⁻¹(μ-μ̂) - n + log(det(Σ̂)/det(Σ))]
      //
      // For fixed mean, worst-case variance:
      // max_Σ w'Σw s.t. 0.5[tr(Σ̂⁻¹Σ) - n - log det(Σ̂⁻¹Σ)] ≤ η
      //
      // This is a convex optimization problem. Solution: Σ* = Σ̂^{1/2} (I + 2η/n * vv') Σ̂^{1/2}
      // where v = Σ̂^{-1/2}w / ||Σ̂^{-1/2}w||
      // Worst-case variance = w'Σ̂w * (1 + 2η/n) + O(η²)

      const nominalVar = quadraticForm(weights, referenceCov, numAssets);

      // First-order approximation for small η
      const correction = (2 * radius * nominalVar) / numAssets;

      // More accurate: solve via dual
      // The worst-case variance multiplier is (1 + 2η/n) for small η
      return nominalVar * (1 + correction);
    },

    worstCaseReturn(weights: Weights): number {
      // inf_{P: D_KL≤η} E_P[w'X] = w'μ̂ - sqrt(2η * w'Σ̂w)
      const nominalTerm = dotProduct(weights, referenceMean);
      const sigmaW = matrixVectorMultiply(
        referenceCov,
        weights,
        numAssets,
        numAssets,
      );
      const sqrtTerm = Math.sqrt(2 * radius * dotProduct(weights, sigmaW));
      return nominalTerm - sqrtTerm;
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check if (mean, covariance) is in KL-divergence ball
      // D_KL = 0.5[tr(Σ̂⁻¹Σ) + (μ-μ̂)'Σ̂⁻¹(μ-μ̂) - n + log(det(Σ̂)/det(Σ))]

      // Mean term
      const meanDiff = new Float64Array(numAssets);
      for (let i = 0; i < numAssets; i++) {
        meanDiff[i] = mean[i] - referenceMean[i];
      }
      const meanTerm = quadraticForm(meanDiff, refCovInv, numAssets);

      // Covariance term
      // tr(Σ̂⁻¹Σ)
      let traceTerm = 0;
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          traceTerm +=
            refCovInv[i * numAssets + j] * covariance[j * numAssets + i];
        }
      }

      // log det term
      const covChol = choleskyDecompose(covariance, numAssets);
      const covLogDet = logDeterminant(covChol, numAssets);
      const logDetTerm = refLogDet - covLogDet;

      const klDiv = 0.5 * (traceTerm + meanTerm - numAssets + logDetTerm);

      return klDiv <= radius + 1e-8;
    },

    getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix } {
      return {
        mean: asExpectedReturns(new Float64Array(referenceMean)),
        covariance: asCovarianceMatrix(new Float64Array(referenceCov)),
      };
    },
  };
}

/**
 * Create KL-divergence ambiguity set from returns data
 */
export function createKLDivergenceAmbiguitySetFromData(
  returns: Float64Array,
  numAssets: number,
  numObservations: number,
  confidenceLevel: number = 0.95,
): {
  set: AmbiguitySet;
  nominalMean: ExpectedReturns;
  nominalCovariance: CovarianceMatrix;
} {
  // Compute sample mean and covariance
  const nominalMeanData = new Float64Array(numAssets);
  for (let i = 0; i < numAssets; i++) {
    let sum = 0;
    for (let t = 0; t < numObservations; t++) {
      sum += returns[t * numAssets + i];
    }
    nominalMeanData[i] = sum / numObservations;
  }
  const nominalMean = asExpectedReturns(nominalMeanData);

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
  const nominalCovariance = asCovarianceMatrix(nominalCovarianceData);

  // Data-driven radius selection
  // For Gaussian: 2T * D_KL ~ χ²(n(n+1)/2) asymptotically
  // D_KL = χ²_{df, 1-α} / (2T)
  const df = (numAssets * (numAssets + 1)) / 2;
  const chi2Quantile = chiSquaredQuantile(df, confidenceLevel);
  const radius = chi2Quantile / (2 * numObservations);

  const config: KLDivergenceAmbiguitySetConfig = {
    type: "kl-divergence",
    confidenceLevel,
    dataDriven: true,
    radius,
    referenceMean: nominalMean,
    referenceCovariance: nominalCovariance,
  };

  const set = createKLDivergenceAmbiguitySet(
    config,
    nominalMean,
    nominalCovariance,
  );

  return { set, nominalMean, nominalCovariance };
}

/**
 * Distributionally robust CVaR under KL-divergence ambiguity
 * sup_{P: D_KL(P||P̂)≤η} CVaR_α^P(w'X)
 *
 * For exponential family distributions, this has tractable dual form
 */
export function createKLRobustCVaRObjective(
  ambiguitySet: AmbiguitySet,
  confidenceLevel: number = 0.95,
) {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config as KLDivergenceAmbiguitySetConfig;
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
      // sup_{P: D_KL≤η} CVaR_α^P(w'X)
      //
      // The worst-case distribution shifts mean and inflates variance
      // Worst-case mean: w'μ̂ - sqrt(2η w'Σ̂w)
      // Worst-case variance: w'Σ̂w * (1 + 2η/n)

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

      // Gradient of worst-case CVaR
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
      // Return worst-case Gaussian parameters
      const n = numAssets;
      const { mean: refMean, covariance: refCov } = ambiguitySet.getNominal();

      const nominalVar = quadraticForm(weights, refCov, n);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      const worstMean = new Float64Array(refMean);
      const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
      const sqrtTerm = Math.sqrt(2 * radius * nominalVar);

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
 * Distributionally robust mean-variance under KL-divergence ambiguity
 * max_w min_μ max_Σ [w'μ - λ/2 * w'Σw]
 *
 * Worst-case mean: w'μ̂ - sqrt(2η w'Σ̂w)
 * Worst-case variance: w'Σ̂w * (1 + 2η/n)
 */
export function createKLRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
) {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config as KLDivergenceAmbiguitySetConfig;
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

    hessian(weights: Weights): Float64Array {
      const n = numAssets;
      const hess = new Float64Array(n * n);

      const nominalVar = quadraticForm(weights, refCov, n);
      const nominalVol = Math.sqrt(Math.max(nominalVar, 1e-12));

      // Hessian of -sqrt(2η w'Σ̂w)
      const sqrtTerm = Math.sqrt(2 * radius * nominalVar);
      if (sqrtTerm > 1e-12) {
        const sigmaW = matrixVectorMultiply(refCov, weights, n, n);
        const scale1 = radius / sqrtTerm;
        const scale2 = (radius * radius) / (sqrtTerm * nominalVar);

        for (let i = 0; i < n; i++) {
          for (let j = 0; j < n; j++) {
            const idx = i * n + j;
            hess[idx] = -scale1 * refCov[idx] + scale2 * sigmaW[i] * sigmaW[j];
          }
        }
      }

      // Hessian of variance term: -λ * (1 + 2η/n) * Σ̂
      const varScale = riskAversion * (1 + (2 * radius) / n);
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          hess[i * n + j] -= varScale * refCov[i * n + j];
        }
      }

      return hess;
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
