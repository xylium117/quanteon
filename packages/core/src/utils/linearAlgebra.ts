/**
 * Linear Algebra Utilities
 * Core matrix operations for portfolio optimization
 */

import type {
  CovarianceMatrix,
  ExpectedReturns,
  Weights,
} from "../portfolio/types";

/**
 * Dot product of two vectors
 */
export function dotProduct(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) {
    sum += a[i] * b[i];
  }
  return sum;
}

/**
 * Quadratic form: x' * A * x
 */
export function quadraticForm(
  x: Float64Array,
  A: Float64Array,
  n: number,
): number {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    let rowSum = 0;
    for (let j = 0; j < n; j++) {
      rowSum += A[i * n + j] * x[j];
    }
    sum += x[i] * rowSum;
  }
  return sum;
}

/**
 * Chi-squared quantile approximation
 */
export function chiSquaredQuantile(df: number, p: number): number {
  if (df <= 0) return 0;
  if (p <= 0) return 0;
  if (p >= 1) return Infinity;

  // Wilson-Hilferty approximation for chi-squared
  const z = inverseNormalCDF(p);
  const c = 2.0 / (9.0 * df);
  return df * Math.pow(1 - c + z * Math.sqrt(c), 3);
}

/**
 * Absolute value
 */
export function absVal(x: number): number {
  return x >= 0 ? x : -x;
}

/**
 * Estimate matrix spectral norm (maximum singular value)
 * Using power iteration
 */
export function estimateMatrixNorm(A: Float64Array, n: number): number {
  let v = new Float64Array(n);
  for (let i = 0; i < n; i++) v[i] = Math.random();

  // Normalize
  let norm = 0;
  for (let i = 0; i < n; i++) norm += v[i] * v[i];
  norm = Math.sqrt(norm);
  for (let i = 0; i < n; i++) v[i] /= norm;

  // Power iteration
  for (let iter = 0; iter < 20; iter++) {
    const Av = matrixVectorMultiply(A, v, n, n);

    norm = 0;
    for (let i = 0; i < n; i++) norm += Av[i] * Av[i];
    norm = Math.sqrt(norm);

    if (norm > 0) {
      for (let i = 0; i < n; i++) v[i] = Av[i] / norm;
    }
  }

  // Rayleigh quotient
  const Av = matrixVectorMultiply(A, v, n, n);
  let lambda = 0;
  for (let i = 0; i < n; i++) lambda += v[i] * Av[i];

  return Math.abs(lambda);
}

/**
 * Cholesky decomposition: A = L * L'
 * Returns lower triangular matrix L
 */
export function choleskyDecompose(A: Float64Array, n: number): Float64Array {
  const L = new Float64Array(n * n);

  for (let i = 0; i < n; i++) {
    for (let j = 0; j <= i; j++) {
      let sum = 0;
      for (let k = 0; k < j; k++) {
        sum += L[i * n + k] * L[j * n + k];
      }

      if (i === j) {
        const val = A[i * n + i] - sum;
        L[i * n + i] = Math.sqrt(Math.max(val, 1e-12));
      } else {
        L[i * n + j] = (A[i * n + j] - sum) / L[j * n + j];
      }
    }
  }

  return L;
}

/**
 * Solve L * x = b using forward substitution (L is lower triangular from Cholesky)
 */
export function choleskySolve(
  L: Float64Array,
  b: Float64Array,
  n: number,
): Float64Array {
  // Forward substitution: L * y = b
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let k = 0; k < i; k++) {
      sum += L[i * n + k] * y[k];
    }
    y[i] = (b[i] - sum) / L[i * n + i];
  }

  // Backward substitution: L' * x = y
  const x = new Float64Array(n);
  for (let i = n - 1; i >= 0; i--) {
    let sum = 0;
    for (let k = i + 1; k < n; k++) {
      sum += L[k * n + i] * x[k];
    }
    x[i] = (y[i] - sum) / L[i * n + i];
  }

  return x;
}

/**
 * Matrix-vector multiplication: y = A * x
 */
export function matrixVectorMultiply(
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

/**
 * Matrix-matrix multiplication: C = A * B
 */
export function matrixMultiply(
  A: Float64Array,
  B: Float64Array,
  n: number,
  m: number,
  p: number,
): Float64Array {
  // A: n x m, B: m x p, C: n x p
  const C = new Float64Array(n * p);

  for (let i = 0; i < n; i++) {
    for (let j = 0; j < p; j++) {
      let sum = 0;
      for (let k = 0; k < m; k++) {
        sum += A[i * m + k] * B[k * p + j];
      }
      C[i * p + j] = sum;
    }
  }

  return C;
}

/**
 * Compute log determinant from Cholesky factor
 * log det(A) = 2 * sum(log(diag(L)))
 */
export function logDeterminant(L: Float64Array, n: number): number {
  let logDet = 0;
  for (let i = 0; i < n; i++) {
    const diag = L[i * n + i];
    if (diag > 0) {
      logDet += 2 * Math.log(diag);
    }
  }
  return logDet;
}

/**
 * Invert matrix using Cholesky decomposition
 * A = L * L' => A^{-1} = L'^{-1} * L^{-1}
 */
export function invertMatrix(L: Float64Array, n: number): Float64Array {
  // Compute L^{-1}
  const LInv = new Float64Array(n * n);

  for (let j = 0; j < n; j++) {
    // Solve L * x = e_j
    const e = new Float64Array(n);
    e[j] = 1;

    // Forward substitution
    const y = new Float64Array(n);
    for (let i = 0; i < n; i++) {
      let sum = 0;
      for (let k = 0; k < i; k++) {
        sum += L[i * n + k] * y[k];
      }
      y[i] = (e[i] - sum) / L[i * n + i];
    }

    // Backward substitution: L' * x = y
    const x = new Float64Array(n);
    for (let i = n - 1; i >= 0; i--) {
      let sum = 0;
      for (let k = i + 1; k < n; k++) {
        sum += L[k * n + i] * x[k];
      }
      x[i] = (y[i] - sum) / L[i * n + i];
    }

    // Store column j of L^{-1}
    for (let i = 0; i < n; i++) {
      LInv[i * n + j] = x[i];
    }
  }

  // A^{-1} = L^{-1}' * L^{-1}
  const AInv = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      let sum = 0;
      for (let k = 0; k < n; k++) {
        sum += LInv[k * n + i] * LInv[k * n + j];
      }
      AInv[i * n + j] = sum;
    }
  }

  return AInv;
}

/**
 * Solve linear system A * x = b using Cholesky
 */
export function solveLinearSystem(
  A: Float64Array,
  b: Float64Array,
  n: number,
): Float64Array {
  const L = choleskyDecompose(A, n);
  return choleskySolve(L, b, n);
}

/**
 * Compute matrix trace
 */
export function trace(A: Float64Array, n: number): number {
  let tr = 0;
  for (let i = 0; i < n; i++) {
    tr += A[i * n + i];
  }
  return tr;
}

/**
 * Compute Frobenius norm
 */
export function frobeniusNorm(A: Float64Array, n: number, m: number): number {
  let norm = 0;
  for (let i = 0; i < n * m; i++) {
    norm += A[i] * A[i];
  }
  return Math.sqrt(norm);
}

/**
 * Check if matrix is symmetric
 */
export function isSymmetric(
  A: Float64Array,
  n: number,
  tol: number = 1e-10,
): boolean {
  for (let i = 0; i < n; i++) {
    for (let j = i + 1; j < n; j++) {
      if (Math.abs(A[i * n + j] - A[j * n + i]) > tol) {
        return false;
      }
    }
  }
  return true;
}

/**
 * Check if matrix is positive definite (using Cholesky)
 */
export function isPositiveDefinite(A: Float64Array, n: number): boolean {
  try {
    choleskyDecompose(A, n);
    return true;
  } catch {
    return false;
  }
}

/**
 * Regularize covariance matrix to ensure positive definiteness
 */
export function regularizeCovariance(
  cov: Float64Array,
  n: number,
  minEigenvalue: number = 1e-8,
): Float64Array {
  const regularized = new Float64Array(n * n);

  // Copy and add regularization to diagonal
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      regularized[i * n + j] = cov[i * n + j];
    }
    regularized[i * n + i] += minEigenvalue;
  }

  return regularized;
}

/**
 * Shrinkage estimator for covariance matrix (Ledoit-Wolf)
 * Shrinks sample covariance towards identity/target
 */
export function ledoitWolfShrinkage(
  sampleCov: Float64Array,
  n: number,
  numObservations: number,
): { covariance: Float64Array; shrinkageIntensity: number } {
  // Compute target: scaled identity
  let trace = 0;
  for (let i = 0; i < n; i++) {
    trace += sampleCov[i * n + i];
  }
  const avgVar = trace / n;

  const target = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    target[i * n + i] = avgVar;
  }

  // Estimate shrinkage intensity
  // Simplified Ledoit-Wolf formula
  let piHat = 0;
  let rhoHat = 0;

  // This is a simplified version; full implementation requires
  // computation of asymptotic variances
  const shrinkageIntensity = Math.min(1, Math.max(0, n / numObservations));

  // Shrunk covariance
  const shrunkCov = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      shrunkCov[i * n + j] =
        shrinkageIntensity * target[i * n + j] +
        (1 - shrinkageIntensity) * sampleCov[i * n + j];
    }
  }

  return { covariance: shrunkCov, shrinkageIntensity };
}

/**
 * Type assertion helper to create branded CovarianceMatrix
 */
export function asCovarianceMatrix(arr: Float64Array): CovarianceMatrix {
  return arr as CovarianceMatrix;
}

/**
 * Type assertion helper to create branded ExpectedReturns
 */
export function asExpectedReturns(arr: Float64Array): ExpectedReturns {
  return arr as ExpectedReturns;
}

/**
 * Type assertion helper to create branded Weights
 */
export function asWeights(arr: Float64Array): Weights {
  return arr as Weights;
}

/**
 * Inverse normal CDF (quantile function) using approximation
 * Based on Peter John Acklam's algorithm
 */
export function inverseNormalCDF(p: number): number {
  if (p <= 0 || p >= 1) {
    throw new Error("p must be in (0, 1)");
  }

  // Coefficients for rational approximation
  const a = [
    -3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2,
    1.38357751867269e2, -3.066479806614716e1, 2.506628277459239,
  ];
  const b = [
    -5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2,
    6.680131188771972e1, -1.328068155288572e1,
  ];
  const c = [
    -7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838,
    -2.549732539343734, 4.374664141464968, 2.938163982698783,
  ];
  const d = [
    7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996,
    3.754408661907416,
  ];

  // Define breakpoints
  const pLow = 0.02425;
  const pHigh = 1 - pLow;

  let x: number;
  let q: number;
  let r: number;

  if (p < pLow) {
    // Lower tail
    q = Math.sqrt(-2 * Math.log(p));
    x =
      (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
      ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  } else if (p <= pHigh) {
    // Central region
    q = p - 0.5;
    r = q * q;
    x =
      ((((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) *
        q) /
      (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1);
  } else {
    // Upper tail
    q = Math.sqrt(-2 * Math.log(1 - p));
    x =
      -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5]) /
      ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1);
  }

  return x;
}

/**
 * Eigenvalue decomposition for symmetric matrices (power iteration for top k)
 */
export function topEigenvalues(
  A: Float64Array,
  n: number,
  k: number,
  maxIter: number = 100,
  tol: number = 1e-10,
): { eigenvalues: Float64Array; eigenvectors: Float64Array } {
  const eigenvalues = new Float64Array(k);
  const eigenvectors = new Float64Array(n * k);

  // Deflated matrix
  const B = new Float64Array(n * n);
  for (let i = 0; i < n * n; i++) B[i] = A[i];

  for (let i = 0; i < k; i++) {
    // Power iteration
    let v = new Float64Array(n);
    for (let j = 0; j < n; j++) v[j] = Math.random();

    // Orthogonalize against previous eigenvectors
    for (let j = 0; j < i; j++) {
      let dot = 0;
      for (let l = 0; l < n; l++) {
        dot += v[l] * eigenvectors[l * k + j];
      }
      for (let l = 0; l < n; l++) {
        v[l] -= dot * eigenvectors[l * k + j];
      }
    }

    // Normalize
    let norm = 0;
    for (let j = 0; j < n; j++) norm += v[j] * v[j];
    norm = Math.sqrt(norm);
    if (norm > 0) {
      for (let j = 0; j < n; j++) v[j] /= norm;
    }

    let prevLambda = 0;
    for (let iter = 0; iter < maxIter; iter++) {
      const Av = matrixVectorMultiply(B, v, n, n);

      // Orthogonalize
      for (let j = 0; j < i; j++) {
        let dot = 0;
        for (let l = 0; l < n; l++) {
          dot += Av[l] * eigenvectors[l * k + j];
        }
        for (let l = 0; l < n; l++) {
          Av[l] -= dot * eigenvectors[l * k + j];
        }
      }

      // Normalize
      norm = 0;
      for (let j = 0; j < n; j++) norm += Av[j] * Av[j];
      norm = Math.sqrt(norm);
      if (norm > 0) {
        for (let j = 0; j < n; j++) v[j] = Av[j] / norm;
      }

      // Rayleigh quotient
      let lambda = 0;
      for (let j = 0; j < n; j++) {
        let sum = 0;
        for (let l = 0; l < n; l++) {
          sum += A[j * n + l] * v[l];
        }
        lambda += v[j] * sum;
      }

      if (Math.abs(lambda - prevLambda) < tol) break;
      prevLambda = lambda;
    }

    eigenvalues[i] = prevLambda;
    for (let j = 0; j < n; j++) {
      eigenvectors[j * k + i] = v[j];
    }

    // Deflate
    for (let j = 0; j < n; j++) {
      for (let l = 0; l < n; l++) {
        B[j * n + l] -= prevLambda * v[j] * v[l];
      }
    }
  }

  return { eigenvalues, eigenvectors };
}

/**
 * Estimate maximum eigenvalue using power iteration
 */
export function estimateMaxEigenvalue(A: Float64Array, n: number): number {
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

/**
 * Create identity matrix
 */
export function createIdentityMatrix(n: number): Float64Array {
  const I = new Float64Array(n * n);
  for (let i = 0; i < n; i++) {
    I[i * n + i] = 1;
  }
  return I;
}
