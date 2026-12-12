/**
 * Ellipsoidal Ambiguity Set Implementation
 * Uncertainty set defined by ellipsoids: (θ - θ̂)'Ω⁻¹(θ - θ̂) ≤ ρ²
 *
 * For mean: (μ - μ̂)'Ω_μ⁻¹(μ - μ̂) ≤ ρ_μ²
 * For covariance: vec(Σ - Σ̂)'Ω_Σ⁻¹vec(Σ - Σ̂) ≤ ρ_Σ²
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  EllipsoidalAmbiguitySetConfig,
  AmbiguitySet,
} from "./robustTypes";

import {
  choleskyDecompose,
  choleskySolve,
  matrixVectorMultiply,
  asCovarianceMatrix,
  asExpectedReturns,
  asWeights,
  dotProduct,
  quadraticForm,
  estimateMaxEigenvalue,
  inverseNormalCDF,
  chiSquaredQuantile,
  createIdentityMatrix,
} from "../../utils/linearAlgebra";

/**
 * Create an ellipsoidal ambiguity set from configuration
 */
export function createEllipsoidalAmbiguitySet(
  config: EllipsoidalAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;
  const numCovParams = numAssets * numAssets;

  // Default shape matrices (identity if not provided)
  const meanShapeMatrix =
    config.meanShapeMatrix ?? createIdentityMatrix(numAssets);
  const covShapeMatrix =
    config.covShapeMatrix ?? createIdentityMatrix(numCovParams);

  // Pre-compute Cholesky factors for efficient computation
  const meanChol = choleskyDecompose(meanShapeMatrix, numAssets);
  const covChol = choleskyDecompose(covShapeMatrix, numCovParams);

  const meanRadius = config.meanRadius;
  const covRadius = config.covRadius ?? config.meanRadius;

  return {
    id: `ellipsoidal-${config.confidenceLevel}`,
    name: `Ellipsoidal Ambiguity Set (${Math.round(config.confidenceLevel * 100)}%)`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // sup_{μ: (μ-μ̂)'Ω⁻¹(μ-μ̂) ≤ ρ²} c'μ
      // = c'μ̂ + ρ * sqrt(c'Ωc)
      const nominalTerm = dotProduct(c, nominalMean);
      const omegaC = matrixVectorMultiply(
        meanShapeMatrix,
        c,
        numAssets,
        numAssets,
      );
      const sqrtTerm = Math.sqrt(dotProduct(c, omegaC));
      return nominalTerm + meanRadius * sqrtTerm;
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      // sup_{Σ: vec(Σ-Σ̂)'Ω_Σ⁻¹vec(Σ-Σ̂) ≤ ρ²} w'Qw + c'μ
      // For quadratic term in Σ, we need to handle carefully
      // Simplified: use worst-case mean for linear part, and bound quadratic part
      const worstMean = this.worstCaseLinear(c);

      // For quadratic part: sup w'Qw where Q relates to Σ
      // This is complex; use a conservative bound based on spectral norm
      let maxQuad = 0;
      for (let i = 0; i < numAssets; i++) {
        for (let j = 0; j < numAssets; j++) {
          const idx = i * numAssets + j;
          if (Q[idx] > 0) {
            // Upper bound on Σ_ij
            const std_i = Math.sqrt(
              Math.max(nominalCovariance[i * numAssets + i], 1e-12),
            );
            const std_j = Math.sqrt(
              Math.max(nominalCovariance[j * numAssets + j], 1e-12),
            );
            const maxCorr = 1.0;
            maxQuad += Q[idx] * maxCorr * std_i * std_j;
          }
        }
      }

      return worstMean + covRadius * Math.sqrt(maxQuad);
    },

    worstCaseVariance(weights: Weights): number {
      // sup_{Σ: vec(Σ-Σ̂)'Ω_Σ⁻¹vec(Σ-Σ̂) ≤ ρ²} w'Σw
      // = w'Σ̂w + ρ * sqrt(w'Ω_Σ w) where Ω_Σ acts on vec(Σ)
      // For simplicity, use spectral norm bound
      const nominalVar = quadraticForm(weights, nominalCovariance, numAssets);

      // Bound using maximum eigenvalue perturbation
      // w'Σw ≤ w'Σ̂w + ρ * ||w||² * ||Ω_Σ||^(1/2)
      const wNorm2 = dotProduct(weights, weights);
      const omegaNorm = estimateMaxEigenvalue(covShapeMatrix, numCovParams);

      return nominalVar + covRadius * wNorm2 * Math.sqrt(omegaNorm);
    },

    worstCaseReturn(weights: Weights): number {
      // inf_{μ: (μ-μ̂)'Ω⁻¹(μ-μ̂) ≤ ρ²} w'μ
      // = w'μ̂ - ρ * sqrt(w'Ωw)
      const nominalTerm = dotProduct(weights, nominalMean);
      const omegaW = matrixVectorMultiply(
        meanShapeMatrix,
        weights,
        numAssets,
        numAssets,
      );
      const sqrtTerm = Math.sqrt(dotProduct(weights, omegaW));
      return nominalTerm - meanRadius * sqrtTerm;
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check mean: (μ - μ̂)'Ω⁻¹(μ - μ̂) ≤ ρ²
      const meanDiff = new Float64Array(numAssets);
      for (let i = 0; i < numAssets; i++) {
        meanDiff[i] = mean[i] - nominalMean[i];
      }

      // Solve Ω_μ x = meanDiff
      const meanSol = choleskySolve(meanChol, meanDiff, numAssets);
      const meanQuad = dotProduct(meanDiff, meanSol);

      if (meanQuad > meanRadius * meanRadius + 1e-8) {
        return false;
      }

      // Check covariance (simplified - check diagonal and trace)
      if (config.covRadius !== undefined) {
        const covDiff = new Float64Array(numCovParams);
        for (let i = 0; i < numCovParams; i++) {
          covDiff[i] = covariance[i] - nominalCovariance[i];
        }

        const covSol = choleskySolve(covChol, covDiff, numCovParams);
        const covQuad = dotProduct(covDiff, covSol);

        if (covQuad > covRadius * covRadius + 1e-8) {
          return false;
        }
      }

      return true;
    },

    getNominal(): { mean: ExpectedReturns; covariance: CovarianceMatrix } {
      return {
        mean: asExpectedReturns(nominalMean.slice() as Float64Array),
        covariance: asCovarianceMatrix(
          nominalCovariance.slice() as Float64Array,
        ),
      };
    },
  };
}

/**
 * Create ellipsoidal ambiguity set from returns data using statistical estimation
 */
export function createEllipsoidalAmbiguitySetFromData(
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

  const nominalCovariance = asCovarianceMatrix(
    new Float64Array(numAssets * numAssets),
  );
  for (let i = 0; i < numAssets; i++) {
    for (let j = 0; j < numAssets; j++) {
      let sum = 0;
      for (let t = 0; t < numObservations; t++) {
        const diff_i = returns[t * numAssets + i] - nominalMean[i];
        const diff_j = returns[t * numAssets + j] - nominalMean[j];
        sum += diff_i * diff_j;
      }
      nominalCovariance[i * numAssets + j] = sum / (numObservations - 1);
    }
  }

  // Estimate shape matrix for mean (inverse of covariance of mean estimator)
  // Cov(μ̂) = Σ / T
  const meanShapeMatrix = new Float64Array(numAssets * numAssets);
  for (let i = 0; i < numAssets; i++) {
    for (let j = 0; j < numAssets; j++) {
      meanShapeMatrix[i * numAssets + j] =
        nominalCovariance[i * numAssets + j] * numObservations;
    }
  }

  // Radius from chi-squared distribution
  // For mean: T * (μ - μ̂)'Σ⁻¹(μ - μ̂) ~ χ²(n)
  // So ρ² = χ²_{n,1-α} / T
  const chi2Quantile = chiSquaredQuantile(numAssets, confidenceLevel);
  const meanRadius = Math.sqrt(chi2Quantile / numObservations);

  // For covariance, use asymptotic distribution
  // vec(Σ̂ - Σ) ~ N(0, (I + K)(Σ ⊗ Σ)/T) where K is commutation matrix
  // Simplified: use same radius scaled
  const covRadius = meanRadius * Math.sqrt(numAssets);

  const config: EllipsoidalAmbiguitySetConfig = {
    type: "ellipsoidal",
    confidenceLevel,
    dataDriven: true,
    meanShapeMatrix: asCovarianceMatrix(meanShapeMatrix),
    meanRadius,
    covRadius,
  };

  const set = createEllipsoidalAmbiguitySet(
    config,
    nominalMean,
    nominalCovariance,
  );

  return { set, nominalMean, nominalCovariance };
}

/**
 * Worst-case mean-variance under ellipsoidal uncertainty
 * max_w min_μ max_Σ [w'μ - λ/2 * w'Σw]
 *
 * For ellipsoidal mean uncertainty:
 * min_μ w'μ s.t. (μ-μ̂)'Ω⁻¹(μ-μ̂) ≤ ρ²
 * = w'μ̂ - ρ * sqrt(w'Ωw)
 *
 * For ellipsoidal covariance uncertainty (simplified):
 * max_Σ w'Σw s.t. vec(Σ-Σ̂)'Ω_Σ⁻¹vec(Σ-Σ̂) ≤ ρ²
 * ≈ w'Σ̂w + ρ * sqrt(w'Ω_Σ w)
 */
export function createEllipsoidalRobustMeanVarianceObjective(
  ambiguitySet: AmbiguitySet,
  riskAversion: number = 1.0,
) {
  const numAssets = ambiguitySet.numAssets;
  const { mean: nominalMean, covariance: nominalCov } =
    ambiguitySet.getNominal();
  const config = ambiguitySet.config as EllipsoidalAmbiguitySetConfig;

  // Pre-compute Cholesky of mean shape matrix
  const meanChol = choleskyDecompose(
    config.meanShapeMatrix ?? createIdentityMatrix(numAssets),
    numAssets,
  );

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
        config.meanShapeMatrix!,
        weights,
        numAssets,
        numAssets,
      );
      const meanUncertainty =
        config.meanRadius * Math.sqrt(dotProduct(weights, omegaW));

      // Worst-case variance: w'Σ̂w + ρ_Σ * sqrt(w'Ω_Σ w) (approximate)
      const nominalVar = quadraticForm(weights, nominalCov, numAssets);
      const wNorm2 = dotProduct(weights, weights);
      const covRadius = config.covRadius ?? config.meanRadius;
      const omegaNorm = estimateMaxEigenvalue(
        config.meanShapeMatrix!,
        numAssets,
      );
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
      // ∂/∂w = -ρ_μ * Ω_μ w / sqrt(w'Ω_μ w)
      const omegaW = matrixVectorMultiply(
        config.meanShapeMatrix!,
        weights,
        n,
        n,
      );
      const sqrtTerm = Math.sqrt(dotProduct(weights, omegaW));

      if (sqrtTerm > 1e-12) {
        for (let i = 0; i < n; i++) {
          grad[i] -= (config.meanRadius * omegaW[i]) / sqrtTerm;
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
      // ≈ -λ * ρ_Σ * w * sqrt(||Ω_Σ||)
      const covRadius = config.covRadius ?? config.meanRadius;
      const omegaNorm = estimateMaxEigenvalue(config.meanShapeMatrix!, n);
      const varScale = riskAversion * covRadius * Math.sqrt(omegaNorm);

      for (let i = 0; i < n; i++) {
        grad[i] -= varScale * weights[i];
      }

      return grad;
    },

    hessian(weights: Weights): Float64Array {
      const n = numAssets;
      const hess = new Float64Array(n * n);

      // Hessian of -ρ_μ * sqrt(w'Ω_μ w)
      // H = -ρ_μ * [Ω_μ / sqrt(w'Ω_μ w) - Ω_μ w w' Ω_μ / (w'Ω_μ w)^(3/2)]
      const omegaW = matrixVectorMultiply(
        config.meanShapeMatrix!,
        weights,
        n,
        n,
      );
      const quadForm = dotProduct(weights, omegaW);
      const sqrtTerm = Math.sqrt(quadForm);

      if (sqrtTerm > 1e-12) {
        const omegaMat = config.meanShapeMatrix!;
        const scale1 = config.meanRadius / sqrtTerm;
        const scale2 = config.meanRadius / (quadForm * sqrtTerm);

        for (let i = 0; i < n; i++) {
          for (let j = 0; j < n; j++) {
            const idx = i * n + j;
            hess[idx] =
              -scale1 * omegaMat[idx] + scale2 * omegaW[i] * omegaW[j];
          }
        }
      }

      // Hessian of -λ/2 * w'Σ̂w = -λ * Σ̂
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          const idx = i * n + j;
          hess[idx] -= riskAversion * nominalCov[idx];
        }
      }

      // Hessian of variance uncertainty term: -λ * ρ_Σ * sqrt(||Ω||) * I
      const covRadius = config.covRadius ?? config.meanRadius;
      const omegaNorm = estimateMaxEigenvalue(config.meanShapeMatrix!, n);
      const varScale = riskAversion * covRadius * Math.sqrt(omegaNorm);

      for (let i = 0; i < n; i++) {
        hess[i * n + i] -= varScale;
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
      const { mean: nominalMean, covariance: nominalCov } =
        ambiguitySet.getNominal();
      const config = ambiguitySet.config as EllipsoidalAmbiguitySetConfig;

      // Worst-case mean: μ̂ - ρ_μ * Ω_μ w / sqrt(w'Ω_μ w)
      const omegaW = matrixVectorMultiply(
        config.meanShapeMatrix!,
        weights,
        n,
        n,
      );
      const sqrtTerm = Math.sqrt(dotProduct(weights, omegaW));

      const worstMean = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        worstMean[i] = nominalMean[i];
        if (sqrtTerm > 1e-12) {
          worstMean[i] -= (config.meanRadius * omegaW[i]) / sqrtTerm;
        }
      }

      // Worst-case covariance (approximate): Σ̂ + ρ_Σ * sqrt(||Ω_Σ||) * I
      const covRadius = config.covRadius ?? config.meanRadius;
      const omegaNorm = estimateMaxEigenvalue(config.meanShapeMatrix!, n);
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
