/**
 * Correlation Analysis for Sensitivity Studies
 */

/**
 * Computes Pearson correlation coefficient between two arrays
 */
export function pearsonCorrelation(x: number[], y: number[]): number {
  const n = Math.min(x.length, y.length);
  if (n < 2) return 0;

  let sumX = 0, sumY = 0, sumXY = 0, sumX2 = 0, sumY2 = 0;
  for (let i = 0; i < n; i++) {
    const xi = x[i], yi = y[i];
    sumX += xi;
    sumY += yi;
    sumXY += xi * yi;
    sumX2 += xi * xi;
    sumY2 += yi * yi;
  }

  const num = n * sumXY - sumX * sumY;
  const den = Math.sqrt((n * sumX2 - sumX * sumX) * (n * sumY2 - sumY * sumY));
  if (den === 0 || isNaN(den)) return 0;
  return Math.max(-1, Math.min(1, num / den));
}

function rankArray(arr: number[]): number[] {
  const n = arr.length;
  const indices = Array.from({ length: n }, (_, i) => i);
  indices.sort((a, b) => arr[a] - arr[b]);
  const ranks = new Array<number>(n);
  let i = 0;
  while (i < n) {
    let j = i;
    while (j + 1 < n && arr[indices[j + 1]] === arr[indices[i]]) j++;
    const avg = (i + j + 2) / 2;
    for (let k = i; k <= j; k++) ranks[indices[k]] = avg;
    i = j + 1;
  }
  return ranks;
}

/**
 * Computes Spearman rank correlation coefficient between two arrays
 */
export function spearmanCorrelation(x: number[], y: number[]): number {
  const n = Math.min(x.length, y.length);
  if (n < 2) return 0;
  return pearsonCorrelation(rankArray(x.slice(0, n)), rankArray(y.slice(0, n)));
}

/**
 * Computes correlation matrix for multiple variables
 * @param variables - Array of variable arrays (each variable is an array of samples)
 * @returns Correlation matrix (k x k)
 */
export function correlationMatrix(variables: number[][]): number[][] {
  const k = variables.length;
  const matrix: number[][] = Array.from({ length: k }, () => new Array(k).fill(0));
  for (let i = 0; i < k; i++) {
    matrix[i][i] = 1;
    for (let j = i + 1; j < k; j++) {
      const r = pearsonCorrelation(variables[i], variables[j]);
      matrix[i][j] = r;
      matrix[j][i] = r;
    }
  }
  return matrix;
}

/**
 * Computes Spearman correlation matrix for multiple variables
 */
export function spearmanCorrelationMatrix(variables: number[][]): number[][] {
  const k = variables.length;
  const matrix: number[][] = Array.from({ length: k }, () => new Array(k).fill(0));
  for (let i = 0; i < k; i++) {
    matrix[i][i] = 1;
    for (let j = i + 1; j < k; j++) {
      const r = spearmanCorrelation(variables[i], variables[j]);
      matrix[i][j] = r;
      matrix[j][i] = r;
    }
  }
  return matrix;
}

/**
 * Computes Kendall's tau rank correlation
 */
export function kendallTau(x: number[], y: number[]): number {
  const n = Math.min(x.length, y.length);
  if (n < 2) return 0;
  let concordant = 0;
  let discordant = 0;
  for (let i = 0; i < n; i++) {
    for (let j = i + 1; j < n; j++) {
      const dx = x[i] - x[j];
      const dy = y[i] - y[j];
      const prod = dx * dy;
      if (prod > 0) concordant++;
      else if (prod < 0) discordant++;
    }
  }
  const total = (n * (n - 1)) / 2;
  return total > 0 ? (concordant - discordant) / total : 0;
}

/**
 * Computes partial correlation between x and y controlling for control variables
 *
 * @param x - First variable samples
 * @param y - Second variable samples
 * @param controls - Control variable samples (2D array: each inner array is a control variable)
 * @returns Partial correlation coefficient
 */
export function partialCorrelation(
  x: number[],
  y: number[],
  controls: number[][]
): number {
  const n = Math.min(x.length, y.length, ...controls.map(c => c.length));
  if (n < 3 || controls.length === 0) {
    return pearsonCorrelation(x, y);
  }

  // Build design matrix for regression: [1, x, controls...]
  const k = controls.length + 1; // number of predictors (x + controls)

  // Regress x on controls to get residuals
  const xResiduals = getResiduals(x, controls, n);
  // Regress y on controls to get residuals
  const yResiduals = getResiduals(y, controls, n);

  // Correlation of residuals = partial correlation
  return pearsonCorrelation(xResiduals, yResiduals);
}

/**
 * Helper: Get residuals from regressing target on predictors using normal equations
 */
function getResiduals(target: number[], predictors: number[][], n: number): number[] {
  const p = predictors.length;

  // Build X matrix (n x p) and y vector
  const X: number[][] = Array.from({ length: n }, (_, i) =>
    predictors.map(pred => pred[i])
  );
  const y = target.slice(0, n);

  // Compute (X^T X) and (X^T y)
  const XTX: number[][] = Array.from({ length: p }, () => new Array(p).fill(0));
  const XTy: number[] = new Array(p).fill(0);

  for (let i = 0; i < n; i++) {
    for (let j = 0; j < p; j++) {
      XTy[j] += X[i][j] * y[i];
      for (let k = 0; k < p; k++) {
        XTX[j][k] += X[i][j] * X[i][k];
      }
    }
  }

  // Add small ridge for numerical stability
  for (let j = 0; j < p; j++) {
    XTX[j][j] += 1e-10;
  }

  // Solve XTX * beta = XTy using Gaussian elimination
  const beta = solveLinearSystem(XTX, XTy);

  // Compute predictions and residuals
  const residuals: number[] = [];
  for (let i = 0; i < n; i++) {
    let pred = 0;
    for (let j = 0; j < p; j++) {
      pred += X[i][j] * beta[j];
    }
    residuals.push(y[i] - pred);
  }

  return residuals;
}

/**
 * Solves linear system Ax = b using Gaussian elimination with partial pivoting
 */
function solveLinearSystem(A: number[][], b: number[]): number[] {
  const n = A.length;
  const aug = A.map((row, i) => [...row, b[i]]);

  // Forward elimination
  for (let i = 0; i < n; i++) {
    // Partial pivoting
    let maxRow = i;
    for (let k = i + 1; k < n; k++) {
      if (Math.abs(aug[k][i]) > Math.abs(aug[maxRow][i])) {
        maxRow = k;
      }
    }
    [aug[i], aug[maxRow]] = [aug[maxRow], aug[i]];

    // Check for singular matrix
    if (Math.abs(aug[i][i]) < 1e-12) {
      return new Array(n).fill(0);
    }

    // Eliminate below
    for (let k = i + 1; k < n; k++) {
      const factor = aug[k][i] / aug[i][i];
      for (let j = i; j <= n; j++) {
        aug[k][j] -= factor * aug[i][j];
      }
    }
  }

  // Back substitution
  const x = new Array(n).fill(0);
  for (let i = n - 1; i >= 0; i--) {
    let sum = aug[i][n];
    for (let j = i + 1; j < n; j++) {
      sum -= aug[i][j] * x[j];
    }
    x[i] = sum / aug[i][i];
  }

  return x;
}