/**
 * Base Solver Classes and Utilities
 * Common functionality for optimization solvers
 */

import type {
  Solver,
  SolverConfig,
  SolverInfo,
  OptimizationProblem,
  OptimizationSolution,
  SolverStatus,
  ObjectiveFunction,
  Constraint,
  ConstraintSet,
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
} from "../types";

import { asWeights } from "../../utils/linearAlgebra";

/**
 * Default solver configuration
 */
export const DEFAULT_SOLVER_CONFIG: SolverConfig = {
  maxIterations: 1000,
  tolerance: 1e-8,
  warmStart: false,
  verbose: false,
};

/**
 * Validate solver configuration
 */
export function validateSolverConfig(
  config: Partial<SolverConfig>,
): SolverConfig {
  return {
    ...DEFAULT_SOLVER_CONFIG,
    ...config,
    maxIterations: Math.max(
      1,
      config.maxIterations ?? DEFAULT_SOLVER_CONFIG.maxIterations,
    ),
    tolerance: Math.max(
      1e-12,
      config.tolerance ?? DEFAULT_SOLVER_CONFIG.tolerance,
    ),
  };
}

/**
 * Check if problem is compatible with solver
 */
export function checkProblemCompatibility(
  problem: OptimizationProblem,
  supportedObjectives: readonly string[],
  supportedConstraints: readonly string[],
): boolean {
  // Check objective
  if (!supportedObjectives.includes(problem.objective.type)) {
    return false;
  }

  // Check constraints
  for (const constraint of problem.constraints.constraints) {
    if (!supportedConstraints.includes(constraint.type)) {
      return false;
    }
  }

  return true;
}

/**
 * Create initial weights for warm start
 */
export function createInitialWeights(
  problem: OptimizationProblem,
  config: SolverConfig,
): Weights {
  const n = problem.numAssets;

  if (config.warmStart && config.initialWeights) {
    // Use provided initial weights
    const weights = asWeights(new Float64Array(n));
    for (let i = 0; i < n; i++) {
      weights[i] = config.initialWeights![i];
    }
    return projectToFeasibleSet(weights, problem);
  }

  // Default: equal weights
  const weights = asWeights(new Float64Array(n));
  for (let i = 0; i < n; i++) {
    weights[i] = 1 / n;
  }

  return projectToFeasibleSet(weights, problem);
}

/**
 * Project weights onto feasible set (basic box constraints only)
 */
export function projectToFeasibleSet(
  weights: Weights,
  problem: OptimizationProblem,
): Weights {
  const n = weights.length;
  const projected = asWeights(new Float64Array(n));

  // Find box constraints
  let lower: Float64Array | null = null;
  let upper: Float64Array | null = null;

  for (const constraint of problem.constraints.boxes) {
    if (constraint.enabled) {
      lower = constraint.lower;
      upper = constraint.upper;
      break;
    }
  }

  // Apply box constraints
  for (let i = 0; i < n; i++) {
    let w = weights[i];
    if (lower) w = Math.max(w, lower[i]);
    if (upper) w = Math.min(w, upper[i]);
    projected[i] = w;
  }

  // Renormalize to satisfy sum-to-one (if equality constraint exists)
  const eqConstraints = problem.constraints.equalities;
  if (eqConstraints.length > 0) {
    // Simple renormalization for sum-to-one
    let sum = 0;
    for (let i = 0; i < n; i++) {
      sum += projected[i];
    }
    if (sum > 0) {
      for (let i = 0; i < n; i++) {
        projected[i] /= sum;
      }
    }
  }

  return projected;
}

/**
 * Evaluate constraint violations
 */
export function evaluateConstraints(
  weights: Weights,
  constraintSet: ConstraintSet,
): Float64Array {
  const violations: number[] = [];

  // Linear equality constraints: A*w - b = 0
  for (const constraint of constraintSet.equalities) {
    if (!constraint.enabled) continue;
    const n = weights.length;
    for (let i = 0; i < constraint.numConstraints; i++) {
      let sum = 0;
      for (let j = 0; j < n; j++) {
        sum += constraint.A[i * n + j] * weights[j];
      }
      violations.push(sum - constraint.b[i]);
    }
  }

  // Linear inequality constraints: A*w - b ≤ 0 (or ≥ 0)
  for (const constraint of constraintSet.inequalities) {
    if (!constraint.enabled) continue;
    const n = weights.length;
    for (let i = 0; i < constraint.numConstraints; i++) {
      let sum = 0;
      for (let j = 0; j < n; j++) {
        sum += constraint.A[i * n + j] * weights[j];
      }
      const violation =
        constraint.direction === "<="
          ? sum - constraint.b[i]
          : constraint.b[i] - sum;
      violations.push(violation);
    }
  }

  // Box constraints: lower ≤ w ≤ upper
  for (const constraint of constraintSet.boxes) {
    if (!constraint.enabled) continue;
    for (let i = 0; i < weights.length; i++) {
      if (weights[i] < constraint.lower[i]) {
        violations.push(weights[i] - constraint.lower[i]);
      }
      if (weights[i] > constraint.upper[i]) {
        violations.push(weights[i] - constraint.upper[i]);
      }
    }
  }

  // Non-linear constraints
  for (const constraint of constraintSet.nonlinear) {
    if (!constraint.enabled) continue;
    if (constraint.type === "cardinality") {
      // Count non-zero weights
      let nonZero = 0;
      const threshold = (constraint as any).minWeightThreshold ?? 1e-6;
      for (let i = 0; i < weights.length; i++) {
        if (Math.abs(weights[i]) > threshold) nonZero++;
      }
      violations.push(nonZero - (constraint as any).maxNonZero);
    } else if (constraint.type === "turnover") {
      const tc = constraint as any;
      let turnover = 0;
      for (let i = 0; i < weights.length; i++) {
        turnover += Math.abs(weights[i] - tc.currentWeights[i]);
      }
      if (tc.oneWay) {
        // One-way turnover
        let buyTurnover = 0;
        let sellTurnover = 0;
        for (let i = 0; i < weights.length; i++) {
          const diff = weights[i] - tc.currentWeights[i];
          if (diff > 0) buyTurnover += diff;
          else sellTurnover -= diff;
        }
        turnover = Math.max(buyTurnover, sellTurnover);
      }
      violations.push(turnover - tc.maxTurnover);
    } else if (constraint.type === "sector") {
      const sc = constraint as any;
      const sectorWeights = new Map<string, number>();
      for (let i = 0; i < weights.length; i++) {
        const sector = sc.sectorMap.get(i);
        if (sector) {
          sectorWeights.set(
            sector,
            (sectorWeights.get(sector) ?? 0) + weights[i],
          );
        }
      }
      for (const [sector, weight] of sectorWeights) {
        const maxW = sc.maxSectorWeight.get(sector);
        if (maxW !== undefined && weight > maxW) {
          violations.push(weight - maxW);
        }
        const minW = sc.minSectorWeight?.get(sector);
        if (minW !== undefined && weight < minW) {
          violations.push(minW - weight);
        }
      }
    } else if (constraint.type === "factor-exposure") {
      const fc = constraint as any;
      const n = weights.length;
      const k = fc.targetExposures.length;
      for (let f = 0; f < k; f++) {
        let exposure = 0;
        for (let i = 0; i < n; i++) {
          exposure += weights[i] * fc.factorLoadings[i * k + f];
        }
        const diff = exposure - fc.targetExposures[f];
        if (fc.absolute) {
          violations.push(Math.abs(diff) - fc.tolerance);
        } else {
          violations.push(Math.abs(diff) - fc.tolerance);
        }
      }
    } else if (constraint.type === "transaction-cost") {
      const tcc = constraint as any;
      let cost = 0;
      for (let i = 0; i < weights.length; i++) {
        const trade = Math.abs(weights[i] - tcc.currentWeights[i]);
        cost += tcc.linearCost[i] * trade;
        if (tcc.quadraticCost) {
          cost += tcc.quadraticCost[i] * trade * trade;
        }
      }
      violations.push(cost - tcc.maxCost);
    } else if (constraint.type === "group") {
      const gc = constraint as any;
      const groupWeights = new Map<string, number>();
      for (let i = 0; i < weights.length; i++) {
        const group = gc.groupMap.get(i);
        if (group) {
          groupWeights.set(group, (groupWeights.get(group) ?? 0) + weights[i]);
        }
      }
      for (const [group, weight] of groupWeights) {
        const maxW = gc.maxGroupWeight.get(group);
        if (maxW !== undefined && weight > maxW) {
          violations.push(weight - maxW);
        }
        const minW = gc.minGroupWeight?.get(group);
        if (minW !== undefined && weight < minW) {
          violations.push(minW - weight);
        }
      }
    } else if (constraint.type === "custom") {
      const cc = constraint as any;
      const customViolations = cc.evaluate(weights);
      for (let i = 0; i < customViolations.length; i++) {
        violations.push(customViolations[i]);
      }
    }
  }

  return new Float64Array(violations);
}

/**
 * Check if all constraints are satisfied within tolerance
 */
export function checkConstraintsSatisfied(
  violations: Float64Array,
  tolerance: number = 1e-6,
): boolean {
  for (let i = 0; i < violations.length; i++) {
    if (violations[i] > tolerance) {
      return false;
    }
  }
  return true;
}

/**
 * Compute maximum constraint violation
 */
export function maxConstraintViolation(violations: Float64Array): number {
  let maxV = 0;
  for (let i = 0; i < violations.length; i++) {
    if (violations[i] > maxV) {
      maxV = violations[i];
    }
  }
  return maxV;
}

/**
 * Create optimization solution from solver results
 */
export function createSolution(
  problem: OptimizationProblem,
  weights: Weights,
  objectiveValue: number,
  status: SolverStatus,
  iterations: number,
  solveTimeMs: number,
  diagnostics?: Record<string, unknown>,
): OptimizationSolution {
  const violations = evaluateConstraints(weights, problem.constraints);
  const isOptimal = status === "optimal";

  return {
    problemId: problem.id,
    weights,
    objectiveValue,
    status,
    iterations,
    solveTimeMs,
    constraintViolations: violations,
    isOptimal,
    diagnostics,
  };
}

/**
 * Line search for step size (Armijo backtracking)
 */
export function lineSearch(
  objective: ObjectiveFunction,
  weights: Weights,
  direction: Weights,
  expectedReturns: ExpectedReturns,
  covariance: CovarianceMatrix,
  currentValue: number,
  gradient: Weights,
  alpha: number = 1.0,
  beta: number = 0.5,
  c: number = 1e-4,
  maxSteps: number = 20,
): { alpha: number; value: number; weights: Weights } {
  const n = weights.length;
  const newWeights = asWeights(new Float64Array(n));

  // Compute directional derivative
  let dirDeriv = 0;
  for (let i = 0; i < n; i++) {
    dirDeriv += gradient[i] * direction[i];
  }

  for (let step = 0; step < maxSteps; step++) {
    for (let i = 0; i < n; i++) {
      newWeights[i] = weights[i] + alpha * direction[i];
    }

    const newValue = objective.evaluate(
      newWeights,
      expectedReturns,
      covariance,
    );

    // Armijo condition
    if (newValue >= currentValue + c * alpha * dirDeriv) {
      return { alpha, value: newValue, weights: newWeights };
    }

    alpha *= beta;
  }

  return {
    alpha: 0,
    value: currentValue,
    weights: asWeights(new Float64Array(n)),
  };
}

/**
 * Projected gradient step with constraints
 */
export function projectedGradientStep(
  weights: Weights,
  gradient: Weights,
  stepSize: number,
  problem: OptimizationProblem,
): Weights {
  const n = weights.length;
  const newWeights = asWeights(new Float64Array(n));

  // Gradient step
  for (let i = 0; i < n; i++) {
    newWeights[i] = weights[i] + stepSize * gradient[i];
  }

  // Project onto box constraints
  for (const constraint of problem.constraints.boxes) {
    if (constraint.enabled) {
      for (let i = 0; i < n; i++) {
        newWeights[i] = Math.max(
          constraint.lower[i],
          Math.min(constraint.upper[i], newWeights[i]),
        );
      }
    }
  }

  // Project onto equality constraints (sum-to-one)
  const eqConstraints = problem.constraints.equalities;
  if (eqConstraints.length > 0) {
    // Simple renormalization
    let sum = 0;
    for (let i = 0; i < n; i++) {
      sum += newWeights[i];
    }
    if (sum > 0) {
      for (let i = 0; i < n; i++) {
        newWeights[i] /= sum;
      }
    }
  }

  return newWeights;
}
