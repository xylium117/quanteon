/**
 * Factor Model Ambiguity Set Implementation
 * Uncertainty in factor loadings, factor covariance, and idiosyncratic variance
 *
 * Factor model: Σ = B'FB + D
 * where B is factor loadings (K × N), F is factor covariance (K × K), D is diagonal idiosyncratic variance
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  FactorModelAmbiguitySetConfig,
  AmbiguitySet,
} from "./robustTypes";

import {
  choleskyDecompose,
  choleskySolve,
  matrixVectorMultiply,
  asCovarianceMatrix,
  asExpectedReturns,
  asWeights,
} from "../../utils/linearAlgebra";

/**
 * Create a factor model ambiguity set from configuration
 */
export function createFactorModelAmbiguitySet(
  config: FactorModelAmbiguitySetConfig,
  nominalMean: ExpectedReturns,
  nominalCovariance: CovarianceMatrix,
): AmbiguitySet {
  const numAssets = nominalMean.length;
  const numFactors = config.nominalLoadings.length / numAssets;

  // Factor loadings matrix (K × N) stored column-major for efficient access
  const nominalLoadings = config.nominalLoadings; // length K*N

  // Factor covariance matrix (K × K)
  const nominalFactorCov = config.nominalFactorCov; // length K*K

  // Idiosyncratic variance (diagonal N)
  const nominalIdioVar = config.idioVarBounds
    ? midpoint(config.idioVarBounds[0], config.idioVarBounds[1])
    : extractIdiosyncraticVariance(
        nominalCovariance,
        nominalLoadings,
        nominalFactorCov,
        numAssets,
        numFactors,
      );

  const loadingsRadius = config.loadingsRadius;
  const factorCovRadius = config.factorCovRadius;

  // Pre-compute Cholesky of factor covariance for efficiency
  const factorCovChol = choleskyDecompose(nominalFactorCov, numFactors);

  return {
    id: `factor-model-${config.confidenceLevel}`,
    name: `Factor Model Ambiguity Set (${numFactors} factors, ${Math.round(config.confidenceLevel * 100)}%)`,
    config,
    numAssets,

    worstCaseLinear(c: Float64Array): number {
      // For mean returns, assume factor model: μ = B'f + α
      // where f ~ N(f̂, F̂), α is idiosyncratic
      // Worst-case mean depends on uncertainty in B, F, α
      // For simplicity, use nominal mean
      return dotProduct(c, nominalMean);
    },

    worstCaseQuadratic(Q: Float64Array, c: Float64Array): number {
      // Complex: worst-case quadratic under factor model uncertainty
      // Use nominal for linear part, bound quadratic part
      const nominalQuad = quadraticForm(Q, nominalCovariance, numAssets);
      return nominalQuad + this.worstCaseLinear(c);
    },

    worstCaseVariance(weights: Weights): number {
      // sup_{B,F,D ∈ U} w'(B'FB + D)w
      // = sup_B sup_F sup_D w'B'FBw + w'Dw
      //
      // For fixed B, F: w'B'FBw = (Bw)'F(Bw)
      // For fixed B: max_F (Bw)'F(Bw) s.t. ||F - F̂|| ≤ ρ_F
      // For fixed F: max_B (Bw)'F(Bw) s.t. ||B - B̂|| ≤ ρ_B
      // For D: max_D w'Dw s.t. D ∈ [D_min, D_max]

      // Compute Bw
      const Bw = new Float64Array(numFactors);
      for (let k = 0; k < numFactors; k++) {
        let sum = 0;
        for (let i = 0; i < numAssets; i++) {
          sum += nominalLoadings[k * numAssets + i] * weights[i];
        }
        Bw[k] = sum;
      }

      // Worst-case factor covariance contribution
      // max_F (Bw)'F(Bw) = (Bw)'F̂(Bw) + ρ_F * ||Bw||^2
      let factorTerm = 0;
      for (let k = 0; k < numFactors; k++) {
        for (let l = 0; l < numFactors; l++) {
          factorTerm += Bw[k] * nominalFactorCov[k * numFactors + l] * Bw[l];
        }
      }
      const BwNorm2 = dotProduct(Bw, Bw);
      factorTerm += factorCovRadius * BwNorm2;

      // Worst-case loadings contribution (additional uncertainty in B)
      // ||B - B̂||_F ≤ ρ_B
      // This affects Bw term: max_{ΔB: ||ΔB||≤ρ_B} (w'(B̂+ΔB)'F(B̂+ΔB)w)
      // ≈ factorTerm + 2ρ_B * sqrt(factorTerm * w'w) + ρ_B^2 * w'w * ||F||
      const wNorm2 = dotProduct(weights, weights);
      const factorCovNorm = estimateMatrixNorm(nominalFactorCov, numFactors);
      const loadingsTerm =
        2 * loadingsRadius * Math.sqrt(factorTerm * wNorm2) +
        loadingsRadius * loadingsRadius * wNorm2 * factorCovNorm;

      // Worst-case idiosyncratic variance
      let idioTerm = 0;
      if (config.idioVarBounds) {
        for (let i = 0; i < numAssets; i++) {
          idioTerm += weights[i] * weights[i] * config.idioVarBounds[1][i];
        }
      } else {
        // Use nominal with multiplier
        for (let i = 0; i < numAssets; i++) {
          idioTerm += weights[i] * weights[i] * nominalIdioVar[i] * 1.5;
        }
      }

      return factorTerm + loadingsTerm + idioTerm;
    },

    worstCaseReturn(weights: Weights): number {
      // inf E[w'r] under factor model uncertainty
      // For conservative estimate, use nominal
      return dotProduct(weights, nominalMean);
    },

    contains(mean: ExpectedReturns, covariance: CovarianceMatrix): boolean {
      // Check if covariance can be decomposed as B'FB + D with B,F,D in uncertainty sets
      // This requires factor model fitting; simplified check

      // Check idiosyncratic variance bounds
      if (config.idioVarBounds) {
        for (let i = 0; i < numAssets; i++) {
          // Approximate idiosyncratic variance
          let modelVar = 0;
          for (let k = 0; k < numFactors; k++) {
            for (let l = 0; l < numFactors; l++) {
              modelVar +=
                nominalLoadings[k * numAssets + i] *
                nominalFactorCov[k * numFactors + l] *
                nominalLoadings[l * numAssets + i];
            }
          }
          const idio = covariance[i * numAssets + i] - modelVar;
          if (
            idio < config.idioVarBounds[0][i] ||
            idio > config.idioVarBounds[1][i]
          ) {
            return false;
          }
        }
      }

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
 * Create factor model ambiguity set from returns data
 */
export function createFactorModelAmbiguitySetFromData(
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

  // Estimate factor model using PCA
  const { loadings, factorCov, idioVar } = estimateFactorModelPCA(
    nominalCovariance,
    numAssets,
    numFactors,
  );

  // Compute uncertainty radii from estimation error
  // Standard error of loadings: ~ 1/sqrt(T)
  const loadingsRadius = 1.96 / Math.sqrt(numObservations); // 95% CI

  // Standard error of factor covariance: ~ 1/sqrt(T)
  const factorCovRadius = 1.96 / Math.sqrt(numObservations);

  // Idiosyncratic variance bounds
  const idioVarBounds: [Float64Array, Float64Array] = [
    new Float64Array(numAssets),
    new Float64Array(numAssets),
  ];
  for (let i = 0; i < numAssets; i++) {
    const se = Math.sqrt(
      (2 * idioVar[i] * idioVar[i]) / (numObservations - numFactors),
    );
    idioVarBounds[0][i] = Math.max(0, idioVar[i] - 1.96 * se);
    idioVarBounds[1][i] = idioVar[i] + 1.96 * se;
  }

  const config: FactorModelAmbiguitySetConfig = {
    type: "factor-model",
    confidenceLevel,
    dataDriven: true,
    nominalLoadings: loadings,
    loadingsRadius,
    nominalFactorCov: factorCov,
    factorCovRadius,
    idioVarBounds,
  };

  const set = createFactorModelAmbiguitySet(
    config,
    nominalMean,
    nominalCovariance,
  );

  return { set, nominalMean, nominalCovariance, loadings, factorCov, idioVar };
}

/**
 * Robust risk parity under factor model ambiguity
 * min_w max_{B,F,D ∈ U} Σ_i (RC_i - 1/N)^2
 * where RC_i = w_i * (Σw)_i / (w'Σw)
 */
export function createFactorModelRobustRiskParityObjective(
  ambiguitySet: AmbiguitySet,
) {
  const numAssets = ambiguitySet.numAssets;
  const config = ambiguitySet.config as FactorModelAmbiguitySetConfig;
  const numFactors = config.nominalLoadings.length / numAssets;
  const nominalLoadings = config.nominalLoadings;
  const nominalFactorCov = config.nominalFactorCov;
  const loadingsRadius = config.loadingsRadius;
  const factorCovRadius = config.factorCovRadius;

  return {
    id: "factor-model-robust-risk-parity",
    name: "Factor Model Robust Risk Parity",
    type: "robust-risk-parity" as const,
    config: { type: "robust-risk-parity" as const, ambiguitySet },
    direction: "minimize" as const,

    evaluate(weights: Weights): number {
      // Worst-case risk contributions
      const n = numAssets;

      // Compute worst-case covariance
      const worstCov = computeWorstCaseCovariance(
        weights,
        nominalLoadings,
        nominalFactorCov,
        loadingsRadius,
        factorCovRadius,
        config.idioVarBounds,
        n,
        numFactors,
      );

      // Compute risk contributions under worst-case covariance
      let portVar = 0;
      for (let i = 0; i < n; i++) {
        let sum = 0;
        for (let j = 0; j < n; j++) {
          sum += worstCov[i * n + j] * weights[j];
        }
        portVar += weights[i] * sum;
      }

      if (portVar === 0) return 0;

      const riskContrib = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let marginalRisk = 0;
        for (let j = 0; j < n; j++) {
          marginalRisk += worstCov[i * n + j] * weights[j];
        }
        riskContrib[i] = (weights[i] * marginalRisk) / portVar;
      }

      // Sum of squared deviations from equal risk
      const targetRC = 1 / n;
      let obj = 0;
      for (let i = 0; i < n; i++) {
        const diff = riskContrib[i] - targetRC;
        obj += diff * diff;
      }

      return obj;
    },

    gradient(weights: Weights): Float64Array {
      // Gradient is complex due to worst-case covariance
      // Use numerical gradient for now
      const n = numAssets;
      const grad = new Float64Array(n);
      const eps = 1e-6;
      const baseVal = this.evaluate(weights);

      for (let i = 0; i < n; i++) {
        const weightsPlus = asWeights(new Float64Array(weights));
        weightsPlus[i] += eps;
        // Renormalize
        let sum = 0;
        for (let j = 0; j < n; j++) sum += weightsPlus[j];
        for (let j = 0; j < n; j++) weightsPlus[j] /= sum;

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
      const n = numAssets;
      const numFactors = config.nominalLoadings.length / n;

      const worstCov = computeWorstCaseCovariance(
        weights,
        config.nominalLoadings,
        config.nominalFactorCov,
        config.loadingsRadius,
        config.factorCovRadius,
        config.idioVarBounds,
        n,
        numFactors,
      );

      return {
        mean: asExpectedReturns(
          new Float64Array(ambiguitySet.getNominal().mean),
        ),
        covariance: asCovarianceMatrix(worstCov),
      };
    },
  };
}

/**
 * Compute worst-case covariance matrix under factor model uncertainty
 */
function computeWorstCaseCovariance(
  weights: Weights,
  nominalLoadings: Float64Array,
  nominalFactorCov: Float64Array,
  loadingsRadius: number,
  factorCovRadius: number,
  idioVarBounds: [Float64Array, Float64Array] | undefined,
  numAssets: number,
  numFactors: number,
): CovarianceMatrix {
  const worstCov = new Float64Array(numAssets * numAssets);

  // Worst-case factor term: B'FB with uncertainty in B and F
  // Use worst-case from variance computation

  // First compute Bw for current weights
  const Bw = new Float64Array(numFactors);
  for (let k = 0; k < numFactors; k++) {
    let sum = 0;
    for (let i = 0; i < numAssets; i++) {
      sum += nominalLoadings[k * numAssets + i] * weights[i];
    }
    Bw[k] = sum;
  }

  // Worst-case factor covariance
  const worstFactorCov = new Float64Array(numFactors * numFactors);
  for (let k = 0; k < numFactors; k++) {
    for (let l = 0; l < numFactors; l++) {
      const idx = k * numFactors + l;
      worstFactorCov[idx] = nominalFactorCov[idx];
      if (k === l) {
        worstFactorCov[idx] +=
          factorCovRadius * Math.abs(nominalFactorCov[idx]);
      }
    }
  }

  // Worst-case loadings (perturb to maximize variance)
  // ΔB ≈ ρ_B * (Bw w') / ||Bw|| ||w||
  const wNorm = Math.sqrt(dotProduct(weights, weights));
  const BwNorm = Math.sqrt(dotProduct(Bw, Bw));

  const deltaB = new Float64Array(numFactors * numAssets);
  if (BwNorm > 1e-12 && wNorm > 1e-12) {
    for (let k = 0; k < numFactors; k++) {
      for (let i = 0; i < numAssets; i++) {
        deltaB[k * numAssets + i] =
          (loadingsRadius * Bw[k] * weights[i]) / (BwNorm * wNorm);
      }
    }
  }

  const worstLoadings = new Float64Array(numFactors * numAssets);
  for (let k = 0; k < numFactors; k++) {
    for (let i = 0; i < numAssets; i++) {
      worstLoadings[k * numAssets + i] =
        nominalLoadings[k * numAssets + i] + deltaB[k * numAssets + i];
    }
  }

  // Assemble worst-case covariance: B'FB + D
  for (let i = 0; i < numAssets; i++) {
    for (let j = 0; j < numAssets; j++) {
      let sum = 0;
      for (let k = 0; k < numFactors; k++) {
        for (let l = 0; l < numFactors; l++) {
          sum +=
            worstLoadings[k * numAssets + i] *
            worstFactorCov[k * numFactors + l] *
            worstLoadings[l * numAssets + j];
        }
      }
      worstCov[i * numAssets + j] = sum;
    }
  }

  // Add worst-case idiosyncratic variance
  if (idioVarBounds) {
    for (let i = 0; i < numAssets; i++) {
      worstCov[i * numAssets + i] += idioVarBounds[1][i];
    }
  } else {
    // Add 50% margin
    for (let i = 0; i < numAssets; i++) {
      worstCov[i * numAssets + i] *= 1.5;
    }
  }

  return asCovarianceMatrix(worstCov);
}

/**
 * Estimate factor model using PCA
 */
function estimateFactorModelPCA(
  covariance: CovarianceMatrix,
  numAssets: number,
  numFactors: number,
): { loadings: Float64Array; factorCov: Float64Array; idioVar: Float64Array } {
  // Power iteration for top eigenvectors
  const loadings = new Float64Array(numFactors * numAssets);
  const factorCov = new Float64Array(numFactors * numFactors);
  const idioVar = new Float64Array(numAssets);

  // Initialize loadings matrix
  for (let k = 0; k < numFactors; k++) {
    for (let i = 0; i < numAssets; i++) {
      loadings[k * numAssets + i] = i === k ? 1 : 0.1;
    }
  }

  // Power iteration for each factor
  for (let k = 0; k < numFactors; k++) {
    const v = new Float64Array(numAssets);
    for (let i = 0; i < numAssets; i++) v[i] = loadings[k * numAssets + i];

    // Orthogonalize against previous factors
    for (let j = 0; j < k; j++) {
      let dot = 0;
      for (let i = 0; i < numAssets; i++) {
        dot += v[i] * loadings[j * numAssets + i];
      }
      for (let i = 0; i < numAssets; i++) {
        v[i] -= dot * loadings[j * numAssets + i];
      }
    }

    // Normalize
    let norm = 0;
    for (let i = 0; i < numAssets; i++) norm += v[i] * v[i];
    norm = Math.sqrt(norm);
    if (norm > 0) {
      for (let i = 0; i < numAssets; i++) v[i] /= norm;
    }

    // Power iteration
    for (let iter = 0; iter < 50; iter++) {
      const Av = new Float64Array(numAssets);
      for (let i = 0; i < numAssets; i++) {
        let sum = 0;
        for (let j = 0; j < numAssets; j++) {
          sum += covariance[i * numAssets + j] * v[j];
        }
        Av[i] = sum;
      }

      // Orthogonalize
      for (let j = 0; j < k; j++) {
        let dot = 0;
        for (let i = 0; i < numAssets; i++) {
          dot += Av[i] * loadings[j * numAssets + i];
        }
        for (let i = 0; i < numAssets; i++) {
          Av[i] -= dot * loadings[j * numAssets + i];
        }
      }

      // Normalize
      norm = 0;
      for (let i = 0; i < numAssets; i++) norm += Av[i] * Av[i];
      norm = Math.sqrt(norm);
      if (norm > 0) {
        for (let i = 0; i < numAssets; i++) v[i] = Av[i] / norm;
      } else break;
    }

    // Store eigenvector
    for (let i = 0; i < numAssets; i++) {
      loadings[k * numAssets + i] = v[i];
    }

    // Eigenvalue
    let lambda = 0;
    for (let i = 0; i < numAssets; i++) {
      let sum = 0;
      for (let j = 0; j < numAssets; j++) {
        sum += covariance[i * numAssets + j] * v[j];
      }
      lambda += v[i] * sum;
    }
    factorCov[k * numFactors + k] = lambda;
  }

  // Compute idiosyncratic variance
  for (let i = 0; i < numAssets; i++) {
    let modelVar = 0;
    for (let k = 0; k < numFactors; k++) {
      modelVar +=
        loadings[k * numAssets + i] *
        loadings[k * numAssets + i] *
        factorCov[k * numFactors + k];
    }
    idioVar[i] = Math.max(covariance[i * numAssets + i] - modelVar, 1e-8);
  }

  return { loadings, factorCov, idioVar };
}

/**
 * Extract idiosyncratic variance from full covariance using factor model
 */
function extractIdiosyncraticVariance(
  covariance: CovarianceMatrix,
  loadings: Float64Array,
  factorCov: Float64Array,
  numAssets: number,
  numFactors: number,
): Float64Array {
  const idioVar = new Float64Array(numAssets);
  for (let i = 0; i < numAssets; i++) {
    let modelVar = 0;
    for (let k = 0; k < numFactors; k++) {
      for (let l = 0; l < numFactors; l++) {
        modelVar +=
          loadings[k * numAssets + i] *
          factorCov[k * numFactors + l] *
          loadings[l * numAssets + i];
      }
    }
    idioVar[i] = Math.max(covariance[i * numAssets + i] - modelVar, 1e-8);
  }
  return idioVar;
}

function midpoint(a: Float64Array, b: Float64Array): Float64Array {
  const n = a.length;
  const m = new Float64Array(n);
  for (let i = 0; i < n; i++) m[i] = (a[i] + b[i]) / 2;
  return m;
}

function dotProduct(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    sum += a[i] * b[i];
  }
  return sum;
}

function quadraticForm(Q: Float64Array, A: Float64Array, n: number): number {
  let result = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      result += Q[i * n + j] * A[i * n + j];
    }
  }
  return result;
}

function estimateMatrixNorm(A: Float64Array, n: number): number {
  // Frobenius norm
  let norm = 0;
  for (let i = 0; i < n * n; i++) {
    norm += A[i] * A[i];
  }
  return Math.sqrt(norm);
}
