/**
 * Sobol Variance-Based Global Sensitivity Indices (Saltelli estimator)
 *
 * Implements Saltelli's sampling scheme for efficient estimation of
 * first-order and total-order Sobol indices.
 */

import { createSeededRNG } from '../random/rng';

export interface ParamDistribution {
  name: string;
  sample: (u: number) => number;
}

export interface SobolConfig {
  nSamples?: number;
  seed?: number;
}

export interface SobolResult {
  parameter: string;
  firstOrder: number;
  totalOrder: number;
}

export interface SobolAnalysisResult {
  parameters: SobolResult[];
  totalVariance: number;
  nSamples: number;
}

/**
 * Generates Saltelli sample matrices (A, B, and AB_i matrices)
 *
 * Saltelli scheme: For k parameters and n base samples:
 * - Matrix A: n x k
 * - Matrix B: n x k
 * - Matrices AB_i: n x k (A with column i from B)
 * Total: n * (k + 2) model evaluations
 */
function generateSaltelliSamples(
  params: ParamDistribution[],
  n: number,
  rng: () => number
): { A: number[][]; B: number[][]; AB: number[][][] } {
  const k = params.length;

  // Generate independent sample matrices A and B
  const A: number[][] = Array.from({ length: n }, () =>
    params.map((p) => p.sample(rng()))
  );
  const B: number[][] = Array.from({ length: n }, () =>
    params.map((p) => p.sample(rng()))
  );

  // Generate AB_i matrices
  const AB: number[][][] = [];
  for (let i = 0; i < k; i++) {
    const ABi: number[][] = A.map((row, rowIdx) => {
      const newRow = [...row];
      newRow[i] = B[rowIdx][i];
      return newRow;
    });
    AB.push(ABi);
  }

  return { A, B, AB };
}

/**
 * Computes Sobol variance-based sensitivity indices using Saltelli estimator
 *
 * @param params - Parameter distributions with sampling functions
 * @param evaluate - Model evaluation function taking parameter values
 * @param config - Configuration (nSamples, seed)
 * @returns Sobol analysis results with first-order and total-order indices
 */
export function sobolIndices(
  params: ParamDistribution[],
  evaluate: (values: Record<string, number>) => number,
  config: SobolConfig = {}
): SobolResult[] {
  const n = config.nSamples ?? 500;
  const rng = createSeededRNG(config.seed ?? 42);
  const k = params.length;

  if (k === 0) return [];
  if (n < 2) {
    return params.map((p) => ({ parameter: p.name, firstOrder: 0, totalOrder: 0 }));
  }

  // Generate Saltelli samples
  const { A, B, AB } = generateSaltelliSamples(params, n, rng);

  // Evaluation helper
  const evalRow = (row: number[]): number => {
    const obj: Record<string, number> = {};
    for (let j = 0; j < k; j++) obj[params[j].name] = row[j];
    return evaluate(obj);
  };

  // Evaluate model on A and B matrices
  const yA = A.map(evalRow);
  const yB = B.map(evalRow);

  // Evaluate model on all AB_i matrices
  const yAB: number[][] = AB.map((matrix) => matrix.map(evalRow));

  // Compute overall variance using all samples (Jansen estimator uses pooled variance)
  const allY = [...yA, ...yB, ...yAB.flat()];
  const meanY = allY.reduce((s, v) => s + v, 0) / allY.length;
  const varY = allY.reduce((s, v) => s + (v - meanY) ** 2, 0) / (allY.length - 1);

  if (varY === 0 || isNaN(varY)) {
    return params.map((p) => ({ parameter: p.name, firstOrder: 0, totalOrder: 0 }));
  }

  // Compute Sobol indices for each parameter
  return params.map((p, idx) => {
    const yABi = yAB[idx];

    // Jansen estimator for first-order index
    // S_i = V[E[Y|X_i]] / V[Y] = (1/n) * sum(y_B * (y_ABi - y_A)) / V[Y]
    let sumFirst = 0;
    for (let i = 0; i < n; i++) {
      sumFirst += yB[i] * (yABi[i] - yA[i]);
    }
    const firstOrder = Math.max(0, Math.min(1, sumFirst / (n * varY)));

    // Jansen estimator for total-order index
    // ST_i = E[V[Y|X_{-i}]] / V[Y] = (1/(2n)) * sum((y_A - y_ABi)^2) / V[Y]
    let sumTotal = 0;
    for (let i = 0; i < n; i++) {
      sumTotal += (yA[i] - yABi[i]) ** 2;
    }
    const totalOrder = Math.max(0, Math.min(1, sumTotal / (2 * n * varY)));

    return {
      parameter: p.name,
      firstOrder,
      totalOrder,
    };
  });
}

/**
 * Computes full Sobol analysis with additional diagnostics
 */
export function sobolAnalysis(
  params: ParamDistribution[],
  evaluate: (values: Record<string, number>) => number,
  config: SobolConfig = {}
): SobolAnalysisResult {
  const n = config.nSamples ?? 500;
  const rng = createSeededRNG(config.seed ?? 42);
  const k = params.length;

  if (k === 0) {
    return { parameters: [], totalVariance: 0, nSamples: 0 };
  }

  const { A, B, AB } = generateSaltelliSamples(params, n, rng);

  const evalRow = (row: number[]): number => {
    const obj: Record<string, number> = {};
    for (let j = 0; j < k; j++) obj[params[j].name] = row[j];
    return evaluate(obj);
  };

  const yA = A.map(evalRow);
  const yB = B.map(evalRow);
  const yAB = AB.map((matrix) => matrix.map(evalRow));

  const allY = [...yA, ...yB, ...yAB.flat()];
  const meanY = allY.reduce((s, v) => s + v, 0) / allY.length;
  const varY = allY.reduce((s, v) => s + (v - meanY) ** 2, 0) / (allY.length - 1);

  const parameters = params.map((p, idx) => {
    const yABi = yAB[idx];

    let sumFirst = 0;
    let sumTotal = 0;
    for (let i = 0; i < n; i++) {
      sumFirst += yB[i] * (yABi[i] - yA[i]);
      sumTotal += (yA[i] - yABi[i]) ** 2;
    }

    const firstOrder = varY > 0 ? Math.max(0, Math.min(1, sumFirst / (n * varY))) : 0;
    const totalOrder = varY > 0 ? Math.max(0, Math.min(1, sumTotal / (2 * n * varY))) : 0;

    return {
      parameter: p.name,
      firstOrder,
      totalOrder,
    };
  });

  return {
    parameters,
    totalVariance: varY,
    nSamples: n,
  };
}