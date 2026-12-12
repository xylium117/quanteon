/**
 * Path Signature Methods, Log-Signature Compression & Signature-Kernel MMD
 *
 * Innovative contributions:
 * 1. Lead-Lag Augmented Truncated Path Signature Engine (via Chen's Identity)
 *    capturing quadratic variation and path-dependent geometry in linear time.
 * 2. Hall-Basis / Lyndon Log-Signature Compression (extracting Lévy areas
 *    A_{ij} = 0.5 * (S^{(2)}_{ij} - S^{(2)}_{ji}) to eliminate symmetric redundancy).
 * 3. Signature-Kernel Maximum Mean Discrepancy (Sig-MMD) for non-parametric
 *    regime shift and synthetic-vs-real market distribution testing.
 * 4. Linear-on-Signature Path-Dependent Derivative Pricer (ridge regression
 *    directly on path signatures for Asian / Lookback payoffs).
 */

export interface SignatureResult {
  dimension: number;
  depth: number;
  /** Flattened truncated signature [1, S^(1), S^(2), ...] */
  signature: Float64Array;
  /** Compressed log-signature (level 1 increments + level 2 Lévy areas) */
  logSignature: Float64Array;
}

/**
 * Apply Lead-Lag transform to a 1D price path [x_0, ..., x_N] -> 2D path of length 2N+1.
 * Essential in quantitative finance so that the level-2 signature encodes realized variance.
 */
export function leadLagTransform(path1D: number[]): number[][] {
  if (path1D.length === 0) return [];
  const out: number[][] = [];
  out.push([path1D[0]!, path1D[0]!]);
  for (let i = 1; i < path1D.length; i++) {
    // Lead moves first, lag stays
    out.push([path1D[i - 1]!, path1D[i]!]);
    // Lag catches up
    out.push([path1D[i]!, path1D[i]!]);
  }
  return out;
}

/**
 * Compute truncated path signature up to depth M (supports M = 1, 2, 3) using Chen's Identity:
 *   S(X)_{0, t_{k+1}} = S(X)_{0, t_k} ⊗ exp(ΔX_k)
 * plus Hall-basis log-signature compression (increments + antisymmetric Lévy areas).
 */
export function computePathSignature(
  path: number[][],
  depth = 2,
): SignatureResult {
  const d = path.length > 0 ? path[0]!.length : 0;
  const maxDepth = Math.max(1, Math.min(3, depth));

  if (d === 0 || path.length < 2) {
    return {
      dimension: d,
      depth: maxDepth,
      signature: new Float64Array([1]),
      logSignature: new Float64Array(0),
    };
  }

  let s1 = new Float64Array(d);
  let s2 = maxDepth >= 2 ? new Float64Array(d * d) : new Float64Array(0);
  let s3 = maxDepth >= 3 ? new Float64Array(d * d * d) : new Float64Array(0);

  for (let t = 1; t < path.length; t++) {
    const prev = path[t - 1]!;
    const curr = path[t]!;
    const dx = new Float64Array(d);
    for (let i = 0; i < d; i++) {
      dx[i] = (curr[i] ?? 0) - (prev[i] ?? 0);
    }

    // Chen's identity update in reverse level order so we use previous step's tensors
    if (maxDepth >= 3) {
      for (let i = 0; i < d; i++) {
        for (let j = 0; j < d; j++) {
          const s2ij = s2[i * d + j]!;
          const s1i = s1[i]!;
          const dxj = dx[j]!;
          for (let k = 0; k < d; k++) {
            const dxk = dx[k]!;
            const idx = (i * d + j) * d + k;
            s3[idx] =
              s3[idx]! +
              s2ij * dxk +
              0.5 * s1i * dxj * dxk +
              (dx[i]! * dxj * dxk) / 6.0;
          }
        }
      }
    }

    if (maxDepth >= 2) {
      for (let i = 0; i < d; i++) {
        const s1i = s1[i]!;
        const dxi = dx[i]!;
        for (let j = 0; j < d; j++) {
          const idx = i * d + j;
          s2[idx] = s2[idx]! + s1i * dx[j]! + 0.5 * dxi * dx[j]!;
        }
      }
    }

    for (let i = 0; i < d; i++) {
      s1[i] = s1[i]! + dx[i]!;
    }
  }

  const totalLen = 1 + s1.length + s2.length + s3.length;
  const signature = new Float64Array(totalLen);
  signature[0] = 1.0;
  let offset = 1;
  signature.set(s1, offset);
  offset += s1.length;
  if (maxDepth >= 2) {
    signature.set(s2, offset);
    offset += s2.length;
  }
  if (maxDepth >= 3) {
    signature.set(s3, offset);
  }

  // Log-signature (level 1 increments + level 2 Lévy areas: d + d*(d-1)/2)
  const levyCount = maxDepth >= 2 ? (d * (d - 1)) / 2 : 0;
  const logSignature = new Float64Array(d + levyCount);
  logSignature.set(s1, 0);
  if (maxDepth >= 2) {
    let idx = d;
    for (let i = 0; i < d; i++) {
      for (let j = i + 1; j < d; j++) {
        // Lévy area A_{ij} = 0.5 * (S^(2)_{ij} - S^(2)_{ji})
        logSignature[idx++] = 0.5 * (s2[i * d + j]! - s2[j * d + i]!);
      }
    }
  }

  return { dimension: d, depth: maxDepth, signature, logSignature };
}

/**
 * Truncated Signature Kernel K_sig(X, Y) = <S(X), S(Y)>
 */
export function signatureKernel(
  sigA: Float64Array,
  sigB: Float64Array,
): number {
  const n = Math.min(sigA.length, sigB.length);
  let dot = 0;
  for (let i = 0; i < n; i++) {
    dot += sigA[i]! * sigB[i]!;
  }
  return dot;
}

/**
 * Signature-Kernel Maximum Mean Discrepancy (MMD^2) between two ensembles of paths.
 * Measures distributional distance on path space (0 iff identical distributions).
 */
export function signatureMMD(
  ensembleA: number[][][],
  ensembleB: number[][][],
  depth = 2,
): number {
  if (ensembleA.length === 0 || ensembleB.length === 0) return 0;
  const sigsA = ensembleA.map((p) => computePathSignature(p, depth).signature);
  const sigsB = ensembleB.map((p) => computePathSignature(p, depth).signature);

  const nA = sigsA.length;
  const nB = sigsB.length;

  let meanAA = 0;
  for (let i = 0; i < nA; i++) {
    for (let j = 0; j < nA; j++) {
      meanAA += signatureKernel(sigsA[i]!, sigsA[j]!);
    }
  }
  meanAA /= nA * nA;

  let meanBB = 0;
  for (let i = 0; i < nB; i++) {
    for (let j = 0; j < nB; j++) {
      meanBB += signatureKernel(sigsB[i]!, sigsB[j]!);
    }
  }
  meanBB /= nB * nB;

  let meanAB = 0;
  for (let i = 0; i < nA; i++) {
    for (let j = 0; j < nB; j++) {
      meanAB += signatureKernel(sigsA[i]!, sigsB[j]!);
    }
  }
  meanAB /= nA * nB;

  return Math.max(0, meanAA + meanBB - 2 * meanAB);
}

/**
 * Linear-on-Signature Derivative Pricer:
 * Fits payoff(X) ≈ <theta, Sig(LeadLag(X))> via Ridge Regression on training paths.
 */
export class SignaturePayoffPricer {
  private weights: Float64Array = new Float64Array(0);
  private readonly depth: number;
  private readonly ridgeLambda: number;

  constructor(depth = 2, ridgeLambda = 1e-4) {
    this.depth = depth;
    this.ridgeLambda = ridgeLambda;
  }

  fit(paths1D: number[][], payoffs: number[]): { rSquared: number } {
    const n = Math.min(paths1D.length, payoffs.length);
    if (n === 0) return { rSquared: 0 };

    const features = paths1D
      .slice(0, n)
      .map((p) => computePathSignature(leadLagTransform(p), this.depth).signature);
    const pDim = features[0]!.length;

    // Normal equations: (X^T X + λ I) w = X^T y
    const xtx: number[][] = Array.from({ length: pDim }, () =>
      new Array<number>(pDim).fill(0),
    );
    const xty = new Array<number>(pDim).fill(0);

    for (let i = 0; i < n; i++) {
      const f = features[i]!;
      const y = payoffs[i]!;
      for (let a = 0; a < pDim; a++) {
        xty[a]! += f[a]! * y;
        for (let b = a; b < pDim; b++) {
          xtx[a]![b]! += f[a]! * f[b]!;
        }
      }
    }
    for (let a = 0; a < pDim; a++) {
      for (let b = 0; b < a; b++) xtx[a]![b] = xtx[b]![a]!;
      xtx[a]![a]! += this.ridgeLambda;
    }

    this.weights = Float64Array.from(solveLinearSystem(xtx, xty));

    // Compute R^2
    const meanY = payoffs.slice(0, n).reduce((a, b) => a + b, 0) / n;
    let ssRes = 0;
    let ssTot = 0;
    for (let i = 0; i < n; i++) {
      const pred = this.predictFromSig(features[i]!);
      ssRes += (payoffs[i]! - pred) ** 2;
      ssTot += (payoffs[i]! - meanY) ** 2;
    }
    return { rSquared: ssTot > 1e-12 ? Math.max(0, 1 - ssRes / ssTot) : 1 };
  }

  predict(path1D: number[]): number {
    const sig = computePathSignature(leadLagTransform(path1D), this.depth).signature;
    return this.predictFromSig(sig);
  }

  private predictFromSig(sig: Float64Array): number {
    let sum = 0;
    const len = Math.min(sig.length, this.weights.length);
    for (let i = 0; i < len; i++) sum += sig[i]! * this.weights[i]!;
    return sum;
  }
}

function solveLinearSystem(A: number[][], b: number[]): number[] {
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
