/**
 * Causal Inference for Quantitative Finance
 *
 * Innovative contributions:
 * 1. Double / Debiased Machine Learning (Chernozhukov et al. DML) with K-fold
 *    cross-fitting and Neyman-orthogonal residuals to estimate unbiased causal
 *    factor alpha θ under high-dimensional market confounders.
 * 2. Continuous NOTEARS DAG Structure Learning with differentiable acyclicity
 *    constraint h(W) = tr(exp(W ∘ W)) - d = 0 via Augmented Lagrangian to
 *    discover causal factor graphs directly from return data.
 * 3. Pearl do-Calculus Structural Counterfactual Stress-Tester: cuts incoming
 *    causal edges to intervened macro/factor variables (do(X_j = x*)) to
 *    propagate genuine structural shocks across portfolio returns.
 */

export interface DMLResult {
  /** Unbiased causal treatment effect θ̂ */
  ate: number;
  /** Neyman-orthogonal standard error */
  standardError: number;
  /** t-statistic */
  tStat: number;
  /** Number of cross-fitting folds */
  folds: number;
}

export interface CausalDAGResult {
  /** Weighted adjacency matrix W[i][j] = causal effect i -> j */
  adjacency: number[][];
  /** Node names */
  nodes: string[];
  /** Acyclicity violation h(W) = tr(exp(W ∘ W)) - d */
  acyclicityPenalty: number;
  /** Discovered directed edges above threshold */
  edges: Array<{ from: string; to: string; weight: number }>;
}

export interface CounterfactualShockResult {
  intervenedNode: string;
  shockValue: number;
  baselineMeans: Record<string, number>;
  counterfactualMeans: Record<string, number>;
  causalDeltas: Record<string, number>;
}

/** Ridge regression helper: (X^T X + λ I) w = X^T y */
function fitRidge(X: number[][], y: number[], lambda = 1e-2): number[] {
  const n = X.length;
  const p = n > 0 ? X[0]!.length : 0;
  if (n === 0 || p === 0) return [];

  // Include intercept as last column
  const dim = p + 1;
  const A: number[][] = Array.from({ length: dim }, () =>
    new Array<number>(dim).fill(0),
  );
  const b = new Array<number>(dim).fill(0);

  for (let i = 0; i < n; i++) {
    const row = X[i]!;
    const yi = y[i]!;
    for (let j = 0; j < dim; j++) {
      const xj = j < p ? row[j]! : 1.0;
      b[j]! += xj * yi;
      for (let k = j; k < dim; k++) {
        const xk = k < p ? row[k]! : 1.0;
        A[j]![k]! += xj * xk;
      }
    }
  }
  for (let j = 0; j < dim; j++) {
    for (let k = 0; k < j; k++) A[j]![k] = A[k]![j]!;
    if (j < p) A[j]![j]! += lambda;
  }

  return solveLinear(A, b);
}

function predictRidge(X: number[][], w: number[]): number[] {
  const p = Math.max(0, w.length - 1);
  const intercept = w[p] ?? 0;
  return X.map((row) => {
    let s = intercept;
    for (let j = 0; j < p; j++) s += (row[j] ?? 0) * (w[j] ?? 0);
    return s;
  });
}

function solveLinear(A: number[][], b: number[]): number[] {
  const n = b.length;
  const mat = A.map((row, i) => [...row, b[i]!]);
  for (let col = 0; col < n; col++) {
    let pivot = col;
    for (let row = col + 1; row < n; row++) {
      if (Math.abs(mat[row]![col]!) > Math.abs(mat[pivot]![col]!)) pivot = row;
    }
    const tmp = mat[col]!;
    mat[col] = mat[pivot]!;
    mat[pivot] = tmp;

    const diag = mat[col]![col]!;
    if (Math.abs(diag) < 1e-12) continue;
    for (let j = col; j <= n; j++) mat[col]![j]! /= diag;
    for (let row = 0; row < n; row++) {
      if (row === col) continue;
      const f = mat[row]![col]!;
      for (let j = col; j <= n; j++) mat[row]![j]! -= f * mat[col]![j]!;
    }
  }
  return mat.map((r) => r[n] ?? 0);
}

/**
 * 1. Double / Debiased Machine Learning (DML) Causal Alpha Estimator
 *
 * Model: Y = θ * T + g(X) + ε,   T = m(X) + η
 * Cross-fits outcome nuisance ĝ(X) and treatment nuisance m̂(X), then computes
 * the Neyman-orthogonal partially-linear estimator:
 *   θ̂ = (Σ Ṽ_i Ỹ_i) / (Σ Ṽ_i^2)
 */
export function estimateCausalEffectDML(
  confounders: number[][],
  treatment: number[],
  outcome: number[],
  nFolds = 5,
  ridgeLambda = 1e-2,
): DMLResult {
  const n = Math.min(confounders.length, treatment.length, outcome.length);
  if (n < nFolds * 2) {
    return { ate: 0, standardError: 0, tStat: 0, folds: nFolds };
  }

  const yRes = new Float64Array(n);
  const tRes = new Float64Array(n);
  const foldSize = Math.floor(n / nFolds);

  for (let f = 0; f < nFolds; f++) {
    const valStart = f * foldSize;
    const valEnd = f === nFolds - 1 ? n : (f + 1) * foldSize;

    const trainX: number[][] = [];
    const trainY: number[] = [];
    const trainT: number[] = [];
    const valX: number[][] = [];

    for (let i = 0; i < n; i++) {
      if (i >= valStart && i < valEnd) {
        valX.push(confounders[i]!);
      } else {
        trainX.push(confounders[i]!);
        trainY.push(outcome[i]!);
        trainT.push(treatment[i]!);
      }
    }

    const wY = fitRidge(trainX, trainY, ridgeLambda);
    const wT = fitRidge(trainX, trainT, ridgeLambda);
    const predY = predictRidge(valX, wY);
    const predT = predictRidge(valX, wT);

    for (let i = valStart; i < valEnd; i++) {
      const local = i - valStart;
      yRes[i] = outcome[i]! - predY[local]!;
      tRes[i] = treatment[i]! - predT[local]!;
    }
  }

  let num = 0;
  let den = 0;
  for (let i = 0; i < n; i++) {
    num += tRes[i]! * yRes[i]!;
    den += tRes[i]! * tRes[i]!;
  }
  const ate = den > 1e-12 ? num / den : 0;

  // Influence-function variance estimator
  let psiSq = 0;
  for (let i = 0; i < n; i++) {
    const score = tRes[i]! * (yRes[i]! - ate * tRes[i]!);
    psiSq += score * score;
  }
  const jHat = den / n;
  const variance = jHat > 1e-12 ? psiSq / (n * n * jHat * jHat) : 0;
  const standardError = Math.sqrt(Math.max(0, variance));
  const tStat = standardError > 1e-12 ? ate / standardError : 0;

  return { ate, standardError, tStat, folds: nFolds };
}

/** Matrix exponential tr(exp(A)) via truncated Taylor series for NOTEARS acyclicity */
function matrixExpTraceAndGrad(M: number[][]): {
  trace: number;
  expM: number[][];
} {
  const d = M.length;
  let power: number[][] = Array.from({ length: d }, (_, i) =>
    Array.from({ length: d }, (_, j) => (i === j ? 1 : 0)),
  );
  const expM: number[][] = power.map((r) => [...r]);

  let fact = 1;
  for (let k = 1; k <= 8; k++) {
    fact *= k;
    const next: number[][] = Array.from({ length: d }, () =>
      new Array<number>(d).fill(0),
    );
    for (let i = 0; i < d; i++) {
      for (let j = 0; j < d; j++) {
        let s = 0;
        for (let m = 0; m < d; m++) s += power[i]![m]! * M[m]![j]!;
        next[i]![j] = s;
        expM[i]![j]! += s / fact;
      }
    }
    power = next;
  }

  let trace = 0;
  for (let i = 0; i < d; i++) trace += expM[i]![i]!;
  return { trace, expM };
}

/**
 * 2. NOTEARS Continuous Causal DAG Discovery
 *
 * Minimizes 0.5/n ||X - X W||_F^2 + λ ||W||_1 subject to h(W) = tr(exp(W ∘ W)) - d = 0.
 */
export function discoverCausalDAG(
  data: number[][],
  nodes: string[],
  options: { l1Lambda?: number; threshold?: number; maxIters?: number } = {},
): CausalDAGResult {
  const n = data.length;
  const d = nodes.length;
  const l1 = options.l1Lambda ?? 0.05;
  const threshold = options.threshold ?? 0.15;
  const maxIters = options.maxIters ?? 80;

  // Center data
  const means = new Array<number>(d).fill(0);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < d; j++) means[j]! += data[i]![j] ?? 0;
  }
  for (let j = 0; j < d; j++) means[j]! /= Math.max(1, n);

  const X = data.map((r) => r.map((v, j) => v - means[j]!));

  // Precompute sample covariance S = (1/n) X^T X
  const S: number[][] = Array.from({ length: d }, () =>
    new Array<number>(d).fill(0),
  );
  for (let i = 0; i < n; i++) {
    for (let a = 0; a < d; a++) {
      for (let b = 0; b < d; b++) {
        S[a]![b]! += X[i]![a]! * X[i]![b]!;
      }
    }
  }
  for (let a = 0; a < d; a++) {
    for (let b = 0; b < d; b++) S[a]![b]! /= Math.max(1, n);
  }

  const W: number[][] = Array.from({ length: d }, () =>
    new Array<number>(d).fill(0),
  );

  let rho = 1.0;
  let alpha = 0.0;
  const lr = 0.05;

  for (let iter = 0; iter < maxIters; iter++) {
    // M = W ∘ W
    const M = W.map((row) => row.map((v) => v * v));
    const { trace, expM } = matrixExpTraceAndGrad(M);
    const h = trace - d;

    // Gradient of 0.5/n ||X - X W||^2 is S (W - I)
    for (let i = 0; i < d; i++) {
      for (let j = 0; j < d; j++) {
        if (i === j) {
          W[i]![j] = 0; // No self-loops
          continue;
        }
        let sw = 0;
        for (let k = 0; k < d; k++) sw += S[i]![k]! * W[k]![j]!;
        const lossGrad = sw - S[i]![j]!;
        // ∂h/∂W_{ij} = 2 * W_{ij} * (exp(W ∘ W)^T)_{ij}
        const hGrad = 2 * W[i]![j]! * expM[j]![i]!;
        const augGrad = lossGrad + (alpha + rho * h) * hGrad;

        // Proximal L1 soft-thresholding step
        const cand = W[i]![j]! - lr * augGrad;
        const stepL1 = lr * l1;
        W[i]![j] =
          cand > stepL1 ? cand - stepL1 : cand < -stepL1 ? cand + stepL1 : 0;
      }
    }

    if (iter % 15 === 14) {
      alpha += rho * h;
      rho = Math.min(1e3, rho * 2);
    }
  }

  // Threshold weak edges
  const edges: Array<{ from: string; to: string; weight: number }> = [];
  for (let i = 0; i < d; i++) {
    for (let j = 0; j < d; j++) {
      if (Math.abs(W[i]![j]!) < threshold) {
        W[i]![j] = 0;
      } else {
        edges.push({ from: nodes[i]!, to: nodes[j]!, weight: W[i]![j]! });
      }
    }
  }

  const finalM = W.map((row) => row.map((v) => v * v));
  const { trace: finalTrace } = matrixExpTraceAndGrad(finalM);

  return {
    adjacency: W,
    nodes,
    acyclicityPenalty: Math.max(0, finalTrace - d),
    edges,
  };
}

/**
 * 3. Pearl do-Calculus Structural Counterfactual Stress-Tester
 *
 * Given a linear Structural Causal Model X = W^T X + μ_noise, performs graph
 * mutilation do(X_k = shockValue) by zeroing incoming edges to node k and
 * solving (I - W_mutilated^T) X* = μ_intervened.
 */
export function runStructuralCounterfactual(
  dag: CausalDAGResult,
  baselineMeans: number[],
  intervenedNode: string,
  shockValue: number,
): CounterfactualShockResult {
  const d = dag.nodes.length;
  const kIdx = dag.nodes.indexOf(intervenedNode);
  if (kIdx < 0) {
    throw new Error(`Node '${intervenedNode}' not found in causal DAG`);
  }

  // Baseline structural intercepts: c = (I - W^T) * baselineMeans
  const intercepts = new Array<number>(d).fill(0);
  for (let j = 0; j < d; j++) {
    let parentSum = 0;
    for (let i = 0; i < d; i++) {
      parentSum += dag.adjacency[i]![j]! * (baselineMeans[i] ?? 0);
    }
    intercepts[j] = (baselineMeans[j] ?? 0) - parentSum;
  }

  // Graph mutilation: cut all incoming edges to kIdx and fix X_{kIdx} = shockValue
  const A: number[][] = Array.from({ length: d }, (_, j) =>
    Array.from({ length: d }, (_, i) => {
      if (j === kIdx) return i === kIdx ? 1.0 : 0.0;
      return (i === j ? 1.0 : 0.0) - dag.adjacency[i]![j]!;
    }),
  );
  const rhs = intercepts.map((c, j) => (j === kIdx ? shockValue : c));
  const cfVec = solveLinear(A, rhs);

  const baseRecord: Record<string, number> = {};
  const cfRecord: Record<string, number> = {};
  const deltas: Record<string, number> = {};

  for (let i = 0; i < d; i++) {
    const name = dag.nodes[i]!;
    const base = baselineMeans[i] ?? 0;
    const cf = cfVec[i] ?? base;
    baseRecord[name] = base;
    cfRecord[name] = cf;
    deltas[name] = cf - base;
  }

  return {
    intervenedNode,
    shockValue,
    baselineMeans: baseRecord,
    counterfactualMeans: cfRecord,
    causalDeltas: deltas,
  };
}
