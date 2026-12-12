/**
 * Factor Model Builder & Risk Decomposition for Alternative Risk Premia
 */

import type {
  CovarianceMatrix,
  ExpectedReturns,
  FactorCovariance,
  FactorLoadings,
  FactorModel,
  FactorTimingSignal,
  IdiosyncraticVariance,
  Weights,
} from "./riskPremiaTypes";

export interface PortfolioRiskDecomposition {
  systematicRisk: number;
  idiosyncraticRisk: number;
  totalRisk: number;
  factorExposures: number[];
  factorContributions: number[];
}

/**
 * Extract B[i, k] from FactorModel loadings (supports both 2D number[][] and flat Float64Array).
 */
export function getLoading(
  model: FactorModel,
  assetIdx: number,
  factorIdx: number,
): number {
  const raw = model.loadings as unknown;
  if (Array.isArray(raw)) {
    const row = raw[assetIdx];
    if (Array.isArray(row)) {
      return row[factorIdx] ?? 0;
    }
    return (raw[assetIdx * model.numFactors + factorIdx] as number) ?? 0;
  }
  if (raw instanceof Float64Array) {
    return raw[assetIdx * model.numFactors + factorIdx] ?? 0;
  }
  return 0;
}

/**
 * Build full N x N asset covariance matrix: Sigma = B * Sigma_F * B^T + D
 */
export function buildAssetCovarianceMatrix(model: FactorModel): CovarianceMatrix {
  const N = model.numAssets;
  const K = model.numFactors;
  const cov = new Float64Array(N * N);

  for (let i = 0; i < N; i++) {
    for (let j = i; j < N; j++) {
      let sysCov = 0;
      for (let a = 0; a < K; a++) {
        const bIa = getLoading(model, i, a);
        if (bIa === 0) continue;
        for (let b = 0; b < K; b++) {
          const bJb = getLoading(model, j, b);
          const fCov = model.factorCovariance[a * K + b] ?? 0;
          sysCov += bIa * fCov * bJb;
        }
      }
      const idio = i === j ? (model.idiosyncraticVariance[i] ?? 0) : 0;
      const val = sysCov + idio;
      cov[i * N + j] = val;
      cov[j * N + i] = val;
    }
  }

  return cov as unknown as CovarianceMatrix;
}

/**
 * Compute portfolio factor exposures beta_p = B^T * w
 */
export function computeFactorExposures(
  weights: ArrayLike<number>,
  model: FactorModel,
): number[] {
  const N = model.numAssets;
  const K = model.numFactors;
  const exposures = new Array<number>(K).fill(0);

  for (let k = 0; k < K; k++) {
    let sum = 0;
    for (let i = 0; i < N; i++) {
      sum += (weights[i] ?? 0) * getLoading(model, i, k);
    }
    exposures[k] = sum;
  }

  return exposures;
}

/**
 * Compute expected asset returns: mu = B * (mu_F + timingTilt)
 */
export function computeExpectedAssetReturns(
  model: FactorModel,
  signals: FactorTimingSignal[] = [],
): ExpectedReturns {
  const N = model.numAssets;
  const K = model.numFactors;
  const effectiveFactorReturns = new Float64Array(K);

  for (let k = 0; k < K; k++) {
    effectiveFactorReturns[k] = model.factorReturns[k] ?? 0;
  }

  for (const sig of signals) {
    const idx = model.factorNames.indexOf(sig.factor);
    if (idx >= 0) {
      effectiveFactorReturns[idx] +=
        sig.expectedReturn * sig.signalStrength * sig.confidence;
    }
  }

  const expected = new Float64Array(N);
  for (let i = 0; i < N; i++) {
    let r = 0;
    for (let k = 0; k < K; k++) {
      r += getLoading(model, i, k) * effectiveFactorReturns[k]!;
    }
    expected[i] = r;
  }

  return expected as unknown as ExpectedReturns;
}

/**
 * Decompose portfolio risk into systematic factor risk and idiosyncratic risk.
 */
export function decomposePortfolioRisk(
  weights: Weights | ArrayLike<number>,
  model: FactorModel,
): PortfolioRiskDecomposition {
  const N = model.numAssets;
  const K = model.numFactors;
  const exposures = computeFactorExposures(weights, model);

  // Sigma_F * exposures
  const fSigmaBeta = new Array<number>(K).fill(0);
  let sysVar = 0;
  for (let a = 0; a < K; a++) {
    let rowDot = 0;
    for (let b = 0; b < K; b++) {
      rowDot += (model.factorCovariance[a * K + b] ?? 0) * exposures[b]!;
    }
    fSigmaBeta[a] = rowDot;
    sysVar += exposures[a]! * rowDot;
  }

  let idioVar = 0;
  for (let i = 0; i < N; i++) {
    const w = weights[i] ?? 0;
    idioVar += w * w * (model.idiosyncraticVariance[i] ?? 0);
  }

  sysVar = Math.max(0, sysVar);
  idioVar = Math.max(0, idioVar);
  const totalRisk = Math.sqrt(sysVar + idioVar);
  const systematicRisk = Math.sqrt(sysVar);
  const idiosyncraticRisk = Math.sqrt(idioVar);

  const factorContributions = exposures.map((e, k) =>
    totalRisk > 1e-12 ? (e * fSigmaBeta[k]!) / totalRisk : 0,
  );

  return {
    systematicRisk,
    idiosyncraticRisk,
    totalRisk,
    factorExposures: exposures,
    factorContributions,
  };
}

/**
 * Estimate a FactorModel from historical asset returns [T x N] and factor returns [T x K] via OLS.
 */
export function estimateFactorModelFromReturns(
  assetReturns: number[][],
  factorReturns: number[][],
  factorNames: string[],
  annualizationFactor = 252,
): FactorModel {
  const T = Math.min(assetReturns.length, factorReturns.length);
  if (T === 0) {
    return {
      factorNames,
      loadings: new Float64Array(0) as FactorLoadings,
      factorCovariance: new Float64Array(0) as FactorCovariance,
      idiosyncraticVariance: new Float64Array(0) as IdiosyncraticVariance,
      factorReturns: new Float64Array(0) as ExpectedReturns,
      numFactors: factorNames.length,
      numAssets: 0,
    };
  }

  const N = assetReturns[0]!.length;
  const K = factorNames.length;

  // Mean factor returns
  const factorMeans = new Array<number>(K).fill(0);
  for (let t = 0; t < T; t++) {
    for (let k = 0; k < K; k++) {
      factorMeans[k]! += factorReturns[t]![k] ?? 0;
    }
  }
  for (let k = 0; k < K; k++) factorMeans[k]! /= T;

  // Factor covariance (annualized)
  const fCov = new Float64Array(K * K);
  const denom = Math.max(1, T - 1);
  for (let t = 0; t < T; t++) {
    for (let a = 0; a < K; a++) {
      const da = (factorReturns[t]![a] ?? 0) - factorMeans[a]!;
      for (let b = a; b < K; b++) {
        const db = (factorReturns[t]![b] ?? 0) - factorMeans[b]!;
        fCov[a * K + b] += da * db;
      }
    }
  }
  for (let a = 0; a < K; a++) {
    for (let b = a; b < K; b++) {
      const val = (fCov[a * K + b]! / denom) * annualizationFactor;
      fCov[a * K + b] = val;
      fCov[b * K + a] = val;
    }
  }

  // Solve (F^T F + ridge I) beta_i = F^T r_i for each asset i
  const ftF: number[][] = Array.from({ length: K }, () => new Array<number>(K).fill(0));
  for (let t = 0; t < T; t++) {
    for (let a = 0; a < K; a++) {
      const fa = (factorReturns[t]![a] ?? 0) - factorMeans[a]!;
      for (let b = 0; b < K; b++) {
        const fb = (factorReturns[t]![b] ?? 0) - factorMeans[b]!;
        ftF[a]![b]! += fa * fb;
      }
    }
  }
  for (let k = 0; k < K; k++) ftF[k]![k]! += 1e-6;

  const loadings: number[][] = [];
  const idioVar: number[] = [];

  for (let i = 0; i < N; i++) {
    let rMean = 0;
    for (let t = 0; t < T; t++) rMean += assetReturns[t]![i] ?? 0;
    rMean /= T;

    const ftR = new Array<number>(K).fill(0);
    for (let t = 0; t < T; t++) {
      const dr = (assetReturns[t]![i] ?? 0) - rMean;
      for (let k = 0; k < K; k++) {
        ftR[k]! += ((factorReturns[t]![k] ?? 0) - factorMeans[k]!) * dr;
      }
    }

    const beta = solveSmallLinearSystem(ftF, ftR);
    loadings.push(beta);

    let sse = 0;
    for (let t = 0; t < T; t++) {
      let pred = rMean;
      for (let k = 0; k < K; k++) {
        pred += beta[k]! * ((factorReturns[t]![k] ?? 0) - factorMeans[k]!);
      }
      const res = (assetReturns[t]![i] ?? 0) - pred;
      sse += res * res;
    }
    idioVar.push((sse / Math.max(1, T - K - 1)) * annualizationFactor);
  }

  const annFactorReturns = new Float64Array(K);
  for (let k = 0; k < K; k++) {
    annFactorReturns[k] = factorMeans[k]! * annualizationFactor;
  }

  const flatLoadings = new Float64Array(N * K);
  for (let i = 0; i < N; i++) {
    for (let k = 0; k < K; k++) {
      flatLoadings[i * K + k] = loadings[i]![k] ?? 0;
    }
  }

  return {
    factorNames,
    loadings: flatLoadings as FactorLoadings,
    factorCovariance: fCov as unknown as FactorCovariance,
    idiosyncraticVariance: new Float64Array(idioVar) as IdiosyncraticVariance,
    factorReturns: annFactorReturns as unknown as ExpectedReturns,
    numFactors: K,
    numAssets: N,
  };
}

/**
 * Cross-sectional z-score standardization of raw asset factor scores.
 */
export function standardizeFactorScores(rawScores: number[]): number[] {
  if (rawScores.length === 0) return [];
  const mean = rawScores.reduce((a, b) => a + b, 0) / rawScores.length;
  const variance =
    rawScores.reduce((a, b) => a + (b - mean) ** 2, 0) /
    Math.max(1, rawScores.length - 1);
  const std = Math.sqrt(variance);
  return std > 1e-12
    ? rawScores.map((s) => (s - mean) / std)
    : rawScores.map(() => 0);
}

function solveSmallLinearSystem(A: number[][], b: number[]): number[] {
  const n = b.length;
  const mat = A.map((row, i) => [...row, b[i]!]);

  for (let col = 0; col < n; col++) {
    let pivot = col;
    for (let row = col + 1; row < n; row++) {
      if (Math.abs(mat[row]![col]!) > Math.abs(mat[pivot]![col]!)) {
        pivot = row;
      }
    }
    const tmp = mat[col]!;
    mat[col] = mat[pivot]!;
    mat[pivot] = tmp;

    const diag = mat[col]![col]!;
    if (Math.abs(diag) < 1e-12) continue;

    for (let j = col; j <= n; j++) mat[col]![j]! /= diag;
    for (let row = 0; row < n; row++) {
      if (row === col) continue;
      const factor = mat[row]![col]!;
      for (let j = col; j <= n; j++) {
        mat[row]![j]! -= factor * mat[col]![j]!;
      }
    }
  }

  return mat.map((row) => row[n] ?? 0);
}
