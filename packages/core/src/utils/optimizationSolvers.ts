/**
 * Optimization Solvers for Portfolio Optimization
 * QP solver, Gradient Descent, ADMM for constrained optimization
 */

/**
 * Quadratic Programming solver using active-set method
 * Solves: min 0.5 * x' * H * x + f' * x
 * s.t. Aeq * x = beq, Aineq * x <= bineq, lb <= x <= ub
 */
export function solveQP(
  H: Float64Array,
  f: Float64Array,
  constraints: {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  },
  nVars: number,
): Float64Array {
  const { Aeq, beq, Aineq, bineq, lb, ub } = constraints;
  const nEq = beq.length;
  const nIneq = bineq.length;

  // Initialize with bounds
  let x = new Float64Array(nVars);
  for (let i = 0; i < nVars; i++) {
    const lower = lb[i] === -Infinity ? -1e10 : lb[i];
    const upper = ub[i] === Infinity ? 1e10 : ub[i];
    x[i] = (lower + upper) / 2;
  }

  // Project onto bounds
  projectBounds(x, lb, ub);

  // Active set method
  const maxIter = 1000;
  const tol = 1e-8;

  // Identify active constraints
  let activeEq = new Array(nEq).fill(true);
  let activeIneq = new Array(nIneq).fill(false);

  // Check initial feasibility
  for (let i = 0; i < nIneq; i++) {
    let val = 0;
    for (let j = 0; j < nVars; j++) {
      val += Aineq[i * nVars + j] * x[j];
    }
    if (val > bineq[i] - tol) {
      activeIneq[i] = true;
    }
  }

  for (let iter = 0; iter < maxIter; iter++) {
    // Build KKT system for active constraints
    const nActiveEq = activeEq.filter((a: boolean) => a).length;
    const nActiveIneq = activeIneq.filter((a: boolean) => a).length;
    const nActive = nActiveEq + nActiveIneq;

    if (nActive === 0) {
      // Unconstrained solution: H * x = -f
      const xUnconstrained = solveLinearSystem(
        H,
        f.map((v: number) => -v),
        nVars,
      );
      if (isFeasible(xUnconstrained, constraints, nVars, tol)) {
        return xUnconstrained;
      }
    }

    // Solve KKT system
    // [ H   A_active' ] [ x ] = [ -f ]
    // [ A_active  0   ] [ y ]   [ b_active ]
    const kktSize = nVars + nActive;
    const KKT = new Float64Array(kktSize * kktSize);
    const rhs = new Float64Array(kktSize);

    // Fill H block
    for (let i = 0; i < nVars; i++) {
      for (let j = 0; j < nVars; j++) {
        KKT[i * kktSize + j] = H[i * nVars + j];
      }
      rhs[i] = -f[i];
    }

    // Fill constraint blocks
    let row = nVars;
    // Equality constraints
    for (let i = 0; i < nEq; i++) {
      if (activeEq[i]) {
        for (let j = 0; j < nVars; j++) {
          KKT[row * kktSize + j] = Aeq[i * nVars + j];
          KKT[j * kktSize + row] = Aeq[i * nVars + j];
        }
        rhs[row] = beq[i];
        row++;
      }
    }
    // Inequality constraints
    for (let i = 0; i < nIneq; i++) {
      if (activeIneq[i]) {
        for (let j = 0; j < nVars; j++) {
          KKT[row * kktSize + j] = Aineq[i * nVars + j];
          KKT[j * kktSize + row] = Aineq[i * nVars + j];
        }
        rhs[row] = bineq[i];
        row++;
      }
    }

    // Solve KKT system
    const sol = solveLinearSystem(KKT, rhs, kktSize);
    const xNew = sol.slice(0, nVars);

    // Check if step improves objective
    const objOld = computeObjective(H, f, x);
    const objNew = computeObjective(H, f, xNew);

    if (objNew < objOld - tol) {
      x = xNew;

      // Update active set
      // Add violated constraints
      for (let i = 0; i < nIneq; i++) {
        if (!activeIneq[i]) {
          let val = 0;
          for (let j = 0; j < nVars; j++) {
            val += Aineq[i * nVars + j] * x[j];
          }
          if (val > bineq[i] + tol) {
            activeIneq[i] = true;
          }
        }
      }

      // Remove constraints with negative multipliers (for inequalities)
      // This is simplified - full implementation needs multiplier computation
    } else {
      // Line search
      let alpha = 1.0;
      for (let ls = 0; ls < 20; ls++) {
        const xTrial = new Float64Array(nVars);
        for (let i = 0; i < nVars; i++) {
          xTrial[i] = x[i] + alpha * (xNew[i] - x[i]);
        }
        projectBounds(xTrial, lb, ub);
        const objTrial = computeObjective(H, f, xTrial);
        if (objTrial < objOld) {
          x = xTrial;
          break;
        }
        alpha *= 0.5;
      }
    }

    // Check convergence
    const grad = computeGradient(H, f, x);
    const maxGrad = Math.max(...grad.map((v: number) => Math.abs(v)));
    if (maxGrad < tol) break;
  }

  // Final projection preserving box bounds AND equality budget constraint (Aeq * x = beq)
  if (constraints.Aeq.length === nVars && constraints.beq.length === 1) {
    const target = constraints.beq[0]!;
    let lo = -1e12;
    let hi = 1e12;
    let minSum = 0;
    let maxSum = 0;
    for (let i = 0; i < nVars; i++) {
      const a = constraints.Aeq[i]!;
      if (a > 0) {
        minSum += a * (lb[i] ?? 0);
        maxSum += a * (ub[i] ?? 1);
      }
    }
    const feasibleTarget = Math.min(Math.max(target, minSum), maxSum);
    for (let iter = 0; iter < 80; iter++) {
      const mid = 0.5 * (lo + hi);
      let s = 0;
      for (let i = 0; i < nVars; i++) {
        const a = constraints.Aeq[i]!;
        const xi = Math.min(Math.max(x[i]! - mid * a, lb[i]!), ub[i]!);
        s += a * xi;
      }
      if (s > feasibleTarget) lo = mid;
      else hi = mid;
      if (Math.abs(hi - lo) < 1e-13) break;
    }
    const lam = 0.5 * (lo + hi);
    for (let i = 0; i < nVars; i++) {
      const a = constraints.Aeq[i]!;
      x[i] = Math.min(Math.max(x[i]! - lam * a, lb[i]!), ub[i]!);
    }
  } else {
    projectBounds(x, lb, ub);
  }
  return x;
}

/**
 * Gradient descent with projection for bound constraints
 */
export function solveGradientDescent(
  H: Float64Array,
  f: Float64Array,
  constraints: {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  },
  nVars: number,
  options: {
    maxIterations?: number;
    tolerance?: number;
    stepSize?: number;
  } = {},
): Float64Array {
  const { maxIterations = 1000, tolerance = 1e-6, stepSize = 0.01 } = options;
  const { lb, ub } = constraints;

  // Initialize at bounds midpoint
  let x = new Float64Array(nVars);
  for (let i = 0; i < nVars; i++) {
    const lower = lb[i] === -Infinity ? -1 : lb[i];
    const upper = ub[i] === Infinity ? 1 : ub[i];
    x[i] = (lower + upper) / 2;
  }

  projectBounds(x, lb, ub);

  for (let iter = 0; iter < maxIterations; iter++) {
    const grad = computeGradient(H, f, x);

    // Gradient step
    const xNew = new Float64Array(nVars);
    for (let i = 0; i < nVars; i++) {
      xNew[i] = x[i] - stepSize * grad[i];
    }

    // Project onto bounds
    projectBounds(xNew, lb, ub);

    // Project onto equality constraints (simplified)
    projectEquality(xNew, constraints.Aeq, constraints.beq, nVars);

    // Check convergence
    const diff = xNew.reduce(
      (sum: number, val: number, i: number) => sum + (val - x[i]) ** 2,
      0,
    );
    x = xNew;

    if (diff < tolerance) break;
  }

  return x;
}

/**
 * ADMM solver for consensus optimization
 * Splits problem into local QP + global consensus
 */
export function solveADMM(
  H: Float64Array,
  f: Float64Array,
  constraints: {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  },
  nVars: number,
  options: {
    maxIterations?: number;
    tolerance?: number;
    rho?: number;
  } = {},
): Float64Array {
  const { maxIterations = 1000, tolerance = 1e-6, rho = 1.0 } = options;
  const { Aeq, beq, Aineq, bineq, lb, ub } = constraints;

  // ADMM variables
  let x = new Float64Array(nVars);
  let z = new Float64Array(nVars);
  let u = new Float64Array(nVars); // Dual variable

  // Initialize
  for (let i = 0; i < nVars; i++) {
    const lower = lb[i] === -Infinity ? -1 : lb[i];
    const upper = ub[i] === Infinity ? 1 : ub[i];
    x[i] = (lower + upper) / 2;
    z[i] = x[i];
  }

  // Precompute factorization for x-update
  // (H + rho * I) * x = rho * z - u - f
  const H_rho = new Float64Array(nVars * nVars) as Float64Array<ArrayBuffer>;
  for (let i = 0; i < nVars; i++) {
    for (let j = 0; j < nVars; j++) {
      H_rho[i * nVars + j] = H[i * nVars + j] + (i === j ? rho : 0);
    }
  }

  for (let iter = 0; iter < maxIterations; iter++) {
    // x-update: solve (H + rho*I) x = rho*z - u - f
    const rhs = new Float64Array(nVars) as Float64Array<ArrayBuffer>;
    for (let i = 0; i < nVars; i++) {
      rhs[i] = rho * z[i] - u[i] - f[i];
    }
    x = solveLinearSystem(H_rho, rhs, nVars);

    // z-update: project onto constraints
    z = projectConstraints(x, u, rho, constraints, nVars);

    // u-update: u = u + rho * (x - z)
    for (let i = 0; i < nVars; i++) {
      u[i] += rho * (x[i] - z[i]);
    }

    // Check convergence (primal and dual residuals)
    const primalRes = Math.sqrt(
      x.reduce(
        (sum: number, val: number, i: number) => sum + (val - z[i]) ** 2,
        0,
      ),
    );
    const dualRes = Math.sqrt(
      z.reduce(
        (sum: number, val: number, i: number) =>
          sum + (rho * (val - x[i])) ** 2,
        0,
      ),
    );

    if (primalRes < tolerance && dualRes < tolerance) break;
  }

  return z;
}

/**
 * Compute gradient of quadratic objective: grad = H * x + f
 */
function computeGradient(
  H: Float64Array,
  f: Float64Array,
  x: Float64Array,
): Float64Array {
  const n = x.length;
  const grad = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = 0;
    for (let j = 0; j < n; j++) {
      sum += H[i * n + j] * x[j];
    }
    grad[i] = sum + f[i];
  }
  return grad;
}

/**
 * Compute objective value: 0.5 * x' * H * x + f' * x
 */
function computeObjective(
  H: Float64Array,
  f: Float64Array,
  x: Float64Array,
): number {
  const n = x.length;
  let obj = 0;
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      obj += 0.5 * x[i] * H[i * n + j] * x[j];
    }
    obj += f[i] * x[i];
  }
  return obj;
}

/**
 * Solve linear system A * x = b using LU decomposition
 */
function solveLinearSystem(
  A: Float64Array,
  b: Float64Array,
  n: number,
): Float64Array<ArrayBuffer> {
  // LU decomposition with partial pivoting
  const LU = new Float64Array(n * n);
  LU.set(A);
  const pivot = new Int32Array(n);
  for (let i = 0; i < n; i++) pivot[i] = i;

  // Decompose
  for (let k = 0; k < n; k++) {
    // Find pivot
    let maxRow = k;
    let maxVal = Math.abs(LU[k * n + k]);
    for (let i = k + 1; i < n; i++) {
      const val = Math.abs(LU[i * n + k]);
      if (val > maxVal) {
        maxVal = val;
        maxRow = i;
      }
    }

    if (maxVal < 1e-14) {
      // Singular - add regularization
      LU[k * n + k] += 1e-10;
    }

    // Swap rows
    if (maxRow !== k) {
      for (let j = 0; j < n; j++) {
        const tmp = LU[k * n + j];
        LU[k * n + j] = LU[maxRow * n + j];
        LU[maxRow * n + j] = tmp;
      }
      const tmpP = pivot[k];
      pivot[k] = pivot[maxRow];
      pivot[maxRow] = tmpP;
    }

    // Eliminate
    for (let i = k + 1; i < n; i++) {
      LU[i * n + k] /= LU[k * n + k];
      for (let j = k + 1; j < n; j++) {
        LU[i * n + j] -= LU[i * n + k] * LU[k * n + j];
      }
    }
  }

  // Forward substitution: L * y = Pb
  const y = new Float64Array(n);
  for (let i = 0; i < n; i++) {
    let sum = b[pivot[i]];
    for (let j = 0; j < i; j++) {
      sum -= LU[i * n + j] * y[j];
    }
    y[i] = sum;
  }

  // Back substitution: U * x = y
  const x = new Float64Array(n);
  for (let i = n - 1; i >= 0; i--) {
    let sum = y[i];
    for (let j = i + 1; j < n; j++) {
      sum -= LU[i * n + j] * x[j];
    }
    x[i] = sum / LU[i * n + i];
  }

  return x;
}

/**
 * Project onto bounds
 */
function projectBounds(
  x: Float64Array,
  lb: Float64Array,
  ub: Float64Array,
): void {
  for (let i = 0; i < x.length; i++) {
    if (x[i] < lb[i]) x[i] = lb[i];
    if (x[i] > ub[i]) x[i] = ub[i];
  }
}

/**
 * Project onto equality constraints Aeq * x = beq
 * Using method of Lagrange multipliers
 */
function projectEquality(
  x: Float64Array,
  Aeq: Float64Array,
  beq: Float64Array,
  nVars: number,
): void {
  const nEq = beq.length;
  if (nEq === 0) return;

  // Compute Aeq * x - beq
  const residual = new Float64Array(nEq);
  for (let i = 0; i < nEq; i++) {
    let sum = 0;
    for (let j = 0; j < nVars; j++) {
      sum += Aeq[i * nVars + j] * x[j];
    }
    residual[i] = sum - beq[i];
  }

  // Solve Aeq * Aeq' * lambda = residual
  const AeqAt = new Float64Array(nEq * nEq);
  for (let i = 0; i < nEq; i++) {
    for (let j = 0; j < nEq; j++) {
      let sum = 0;
      for (let k = 0; k < nVars; k++) {
        sum += Aeq[i * nVars + k] * Aeq[j * nVars + k];
      }
      AeqAt[i * nEq + j] = sum;
    }
  }

  const lambda = solveLinearSystem(AeqAt, residual, nEq);

  // x = x - Aeq' * lambda
  for (let j = 0; j < nVars; j++) {
    let sum = 0;
    for (let i = 0; i < nEq; i++) {
      sum += Aeq[i * nVars + j] * lambda[i];
    }
    x[j] -= sum;
  }
}

/**
 * Project onto all constraints (bounds + equality + inequality)
 */
function projectConstraints(
  x: Float64Array,
  u: Float64Array,
  rho: number,
  constraints: {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  },
  nVars: number,
): Float64Array<ArrayBuffer> {
  const { Aeq, beq, Aineq, bineq, lb, ub } = constraints;
  const nEq = beq.length;
  const nIneq = bineq.length;

  // Proximal operator: min ||z - (x + u/rho)||^2 s.t. constraints
  // This is equivalent to projecting x + u/rho onto constraint set
  const target = new Float64Array(nVars) as Float64Array<ArrayBuffer>;
  for (let i = 0; i < nVars; i++) {
    target[i] = x[i] + u[i] / rho;
  }

  // Project onto bounds
  projectBounds(target, lb, ub);

  // Project onto equality constraints
  projectEquality(target, Aeq, beq, nVars);

  // Project onto inequality constraints (simplified: iterative projection)
  for (let iter = 0; iter < 10; iter++) {
    let changed = false;
    for (let i = 0; i < nIneq; i++) {
      let val = 0;
      for (let j = 0; j < nVars; j++) {
        val += Aineq[i * nVars + j] * target[j];
      }
      if (val > bineq[i]) {
        // Project onto half-space
        let A_norm_sq = 0;
        const start = i * nVars;
        const end = (i + 1) * nVars;
        for (let k = start; k < end; k++) {
          A_norm_sq += Aineq[k] * Aineq[k];
        }
        const A_norm = Math.sqrt(A_norm_sq);
        if (A_norm > 0) {
          const excess = (val - bineq[i]) / (A_norm * A_norm);
          for (let j = 0; j < nVars; j++) {
            target[j] -= excess * Aineq[i * nVars + j];
          }
          changed = true;
        }
      }
    }
    // Re-project bounds and equalities
    projectBounds(target, lb, ub);
    projectEquality(target, Aeq, beq, nVars);
    if (!changed) break;
  }

  return target;
}

/**
 * Check feasibility
 */
function isFeasible(
  x: Float64Array,
  constraints: {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  },
  nVars: number,
  tol: number,
): boolean {
  const { Aeq, beq, Aineq, bineq, lb, ub } = constraints;

  // Check bounds
  for (let i = 0; i < nVars; i++) {
    if (x[i] < lb[i] - tol || x[i] > ub[i] + tol) return false;
  }

  // Check equality
  for (let i = 0; i < beq.length; i++) {
    let sum = 0;
    for (let j = 0; j < nVars; j++) {
      sum += Aeq[i * nVars + j] * x[j];
    }
    if (Math.abs(sum - beq[i]) > tol) return false;
  }

  // Check inequality
  for (let i = 0; i < bineq.length; i++) {
    let sum = 0;
    for (let j = 0; j < nVars; j++) {
      sum += Aineq[i * nVars + j] * x[j];
    }
    if (sum > bineq[i] + tol) return false;
  }

  return true;
}
