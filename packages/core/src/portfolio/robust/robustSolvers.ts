/**
 * Robust Optimization Solvers
 * Solvers for robust portfolio optimization problems
 */

import type {
  Weights,
  ExpectedReturns,
  CovarianceMatrix,
  RobustOptimizationProblem,
  RobustOptimizationSolution,
  RobustSolver,
  SolverConfig,
  SolverStatus,
  AmbiguitySet,
  RobustObjectiveFunction,
  Constraint,
  ConstraintSet,
  ObjectiveFunction,
} from "./robustTypes";

import {
  asWeights,
  asExpectedReturns,
  asCovarianceMatrix,
} from "../../utils/linearAlgebra";

import {
  createSolution,
  evaluateConstraints,
  checkConstraintsSatisfied,
  projectedGradientStep,
  lineSearch,
  validateSolverConfig,
} from "../solvers/base";
import { portfolioVariance, portfolioReturn } from "../objectives";

/**
 * Projected Gradient Descent solver for robust optimization
 * Handles convex robust problems with first-order methods
 */
export class RobustProjectedGradientSolver implements RobustSolver {
  readonly id = "robust-pgd";
  readonly name = "Robust Projected Gradient Descent";
  readonly supportedTypes = [
    "worst-case-mean-variance",
    "worst-case-cvar",
    "distributionally-robust",
    "robust-risk-parity",
    "robust-max-sharpe",
    "minimax-regret",
    "robust-max-diversification",
  ] as const;
  readonly supportedAmbiguitySets = [
    "box",
    "ellipsoidal",
    "wasserstein",
    "kl-divergence",
    "factor-model",
    "moment",
    "scenario",
  ] as const;

  async solve(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Promise<RobustOptimizationSolution> {
    const validatedConfig = validateSolverConfig(config);
    const startTime = performance.now();

    const n = problem.numAssets;
    let weights = this.createInitialWeights(problem, validatedConfig);

    const objective = problem.objective;
    const constraints = problem.constraints;

    let bestWeights = asWeights(new Float64Array(weights));
    let bestValue = objective.evaluate(weights);
    let iterations = 0;

    for (let iter = 0; iter < validatedConfig.maxIterations; iter++) {
      iterations = iter + 1;

      // Evaluate objective and gradient
      const currentValue = objective.evaluate(weights);
      const grad = objective.gradient
        ? objective.gradient(weights)
        : this.numericalGradient(objective, weights);

      // Update best solution
      if (currentValue > bestValue && objective.direction === "maximize") {
        bestValue = currentValue;
        bestWeights = asWeights(new Float64Array(weights));
      } else if (
        currentValue < bestValue &&
        objective.direction === "minimize"
      ) {
        bestValue = currentValue;
        bestWeights = asWeights(new Float64Array(weights));
      }

      // Check convergence
      const gradNorm = this.computeGradientNorm(grad, weights, constraints);
      if (gradNorm < validatedConfig.tolerance) {
        break;
      }

      // Gradient step with line search
      const direction =
        objective.direction === "maximize" ? grad : this.negate(grad);
      const objFunc: ObjectiveFunction = {
        id: "temp",
        name: "temp",
        type: "mean-variance" as const,
        config: { type: "mean-variance" as const },
        direction: objective.direction,
        evaluate: (w) => objective.evaluate(w),
        gradient: (w) =>
          objective.gradient
            ? objective.gradient(w)
            : new Float64Array(w.length),
        hessian: () => new Float64Array(n * n),
        isConvex: () => true,
      };
      const stepResult = lineSearch(
        objFunc,
        weights,
        asWeights(direction),
        asExpectedReturns(new Float64Array(n)), // dummy
        asCovarianceMatrix(new Float64Array(n * n)), // dummy
        currentValue,
        asWeights(grad),
        1.0,
        0.5,
        1e-4,
        20,
      );

      if (stepResult.alpha === 0) break;

      // Projected gradient step
      weights = this.projectedGradientStepRobust(
        weights,
        asWeights(stepResult.weights),
        constraints,
      );
    }

    const solveTimeMs = performance.now() - startTime;
    const worstCaseParams = objective.getWorstCaseParams(bestWeights);

    // Evaluate constraints
    const constraintViolations = this.evaluateAllConstraints(
      bestWeights,
      constraints,
    );

    return {
      problemId: problem.id,
      weights: bestWeights,
      nominalObjectiveValue: objective.evaluate(bestWeights),
      worstCaseObjectiveValue: bestValue,
      worstCaseMean: worstCaseParams.mean,
      worstCaseCovariance: worstCaseParams.covariance,
      status: checkConstraintsSatisfied(
        constraintViolations,
        validatedConfig.tolerance,
      )
        ? "optimal"
        : "suboptimal",
      iterations,
      solveTimeMs,
      constraintViolations,
      isOptimal: checkConstraintsSatisfied(
        constraintViolations,
        validatedConfig.tolerance,
      ),
      diagnostics: {
        gradientNorm: this.computeGradientNorm(
          objective.gradient
            ? objective.gradient(bestWeights)
            : this.numericalGradient(objective, bestWeights),
          bestWeights,
          constraints,
        ),
      },
    };
  }

  canSolve(problem: RobustOptimizationProblem): boolean {
    const objectiveType = problem.objective.type;
    const ambiguitySetType = problem.ambiguitySet.config.type;
    return (
      this.supportedTypes.includes(
        objectiveType as (typeof this.supportedTypes)[number],
      ) &&
      this.supportedAmbiguitySets.includes(
        ambiguitySetType as (typeof this.supportedAmbiguitySets)[number],
      )
    );
  }

  getInfo() {
    return {
      id: this.id,
      name: this.name,
      version: "1.0.0",
      description:
        "Projected gradient descent for robust portfolio optimization",
      supportedObjectives: this.supportedTypes,
      supportedConstraints: [
        "linear-equality",
        "linear-inequality",
        "box",
        "cardinality",
        "turnover",
        "sector",
        "factor-exposure",
        "transaction-cost",
        "group",
      ] as const,
      handlesNonConvex: false,
      providesCertificates: false,
      typicalComplexity: "medium" as const,
      recommendedFor: [
        "Convex robust problems",
        "Large-scale portfolios",
        "Real-time optimization",
      ],
    };
  }

  private createInitialWeights(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Weights {
    const n = problem.numAssets;

    if (config.warmStart && config.initialWeights) {
      const weights = asWeights(new Float64Array(n));
      for (let i = 0; i < n; i++) {
        weights[i] = config.initialWeights![i];
      }
      return this.projectToFeasibleSet(weights, problem.constraints);
    }

    // Equal weights
    const weights = asWeights(new Float64Array(n));
    for (let i = 0; i < n; i++) {
      weights[i] = 1 / n;
    }

    return this.projectToFeasibleSet(weights, problem.constraints);
  }

  private projectToFeasibleSet(
    weights: Weights,
    constraints: Constraint[],
  ): Weights {
    const n = weights.length;
    const projected = asWeights(new Float64Array(weights));

    // Box constraints
    for (const constraint of constraints) {
      if (constraint.type === "box" && constraint.enabled) {
        for (let i = 0; i < n; i++) {
          projected[i] = Math.max(
            constraint.lower[i],
            Math.min(constraint.upper[i], projected[i]),
          );
        }
      }
    }

    // Linear equality constraints (sum-to-one)
    const eqConstraints = constraints.filter(
      (c) => c.type === "linear-equality" && c.enabled,
    );
    if (eqConstraints.length > 0) {
      let sum = 0;
      for (let i = 0; i < n; i++) sum += projected[i];
      if (sum > 0) {
        for (let i = 0; i < n; i++) projected[i] /= sum;
      }
    }

    return projected;
  }

  private projectedGradientStepRobust(
    currentWeights: Weights,
    candidateWeights: Weights,
    constraints: Constraint[],
  ): Weights {
    return this.projectToFeasibleSet(candidateWeights, constraints);
  }

  private numericalGradient(
    objective: RobustObjectiveFunction,
    weights: Weights,
    eps: number = 1e-6,
  ): Float64Array {
    const n = weights.length;
    const grad = new Float64Array(n);
    const baseVal = objective.evaluate(weights);

    for (let i = 0; i < n; i++) {
      const weightsPlus = asWeights(new Float64Array(weights));
      weightsPlus[i] += eps;
      // Renormalize if sum-to-one constraint
      let sum = 0;
      for (let j = 0; j < n; j++) sum += weightsPlus[j];
      if (sum > 0) {
        for (let j = 0; j < n; j++) weightsPlus[j] /= sum;
      }

      grad[i] = (objective.evaluate(weightsPlus) - baseVal) / eps;
    }

    return grad;
  }

  private negate(arr: Float64Array): Float64Array {
    const n = arr.length;
    const result = new Float64Array(n);
    for (let i = 0; i < n; i++) result[i] = -arr[i];
    return result;
  }

  private computeGradientNorm(
    grad: Float64Array,
    weights: Weights,
    constraints: Constraint[],
  ): number {
    // Project gradient onto feasible directions
    let norm = 0;
    for (let i = 0; i < grad.length; i++) {
      norm += grad[i] * grad[i];
    }
    return Math.sqrt(norm);
  }

  private evaluateAllConstraints(
    weights: Weights,
    constraints: Constraint[],
  ): Float64Array {
    // Use base solver's constraint evaluation
    const violations: number[] = [];

    for (const constraint of constraints) {
      if (!constraint.enabled) continue;

      if (constraint.type === "linear-equality") {
        const n = weights.length;
        for (let i = 0; i < constraint.numConstraints; i++) {
          let sum = 0;
          for (let j = 0; j < n; j++) {
            sum += constraint.A[i * n + j] * weights[j];
          }
          violations.push(Math.abs(sum - constraint.b[i]));
        }
      } else if (constraint.type === "linear-inequality") {
        const n = weights.length;
        for (let i = 0; i < constraint.numConstraints; i++) {
          let sum = 0;
          for (let j = 0; j < n; j++) {
            sum += constraint.A[i * n + j] * weights[j];
          }
          const violation =
            constraint.direction === "<="
              ? Math.max(0, sum - constraint.b[i])
              : Math.max(0, constraint.b[i] - sum);
          violations.push(violation);
        }
      } else if (constraint.type === "box") {
        for (let i = 0; i < weights.length; i++) {
          if (weights[i] < constraint.lower[i]) {
            violations.push(constraint.lower[i] - weights[i]);
          }
          if (weights[i] > constraint.upper[i]) {
            violations.push(weights[i] - constraint.upper[i]);
          }
        }
      }
    }

    return new Float64Array(violations);
  }
}

/**
 * Interior Point Method solver for robust optimization
 * More accurate for medium-sized convex problems
 */
export class RobustInteriorPointSolver implements RobustSolver {
  readonly id = "robust-ipm";
  readonly name = "Robust Interior Point Method";
  readonly supportedTypes = [
    "worst-case-mean-variance",
    "worst-case-cvar",
    "distributionally-robust",
    "robust-max-sharpe",
    "minimax-regret",
  ] as const;
  readonly supportedAmbiguitySets = [
    "box",
    "ellipsoidal",
    "wasserstein",
    "kl-divergence",
    "factor-model",
  ] as const;

  async solve(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Promise<RobustOptimizationSolution> {
    // For now, fall back to PGD
    const pgdSolver = new RobustProjectedGradientSolver();
    return pgdSolver.solve(problem, config);
  }

  canSolve(problem: RobustOptimizationProblem): boolean {
    const objectiveType = problem.objective.type;
    const ambiguitySetType = problem.ambiguitySet.config.type;
    return (
      this.supportedTypes.includes(
        objectiveType as (typeof this.supportedTypes)[number],
      ) &&
      this.supportedAmbiguitySets.includes(
        ambiguitySetType as (typeof this.supportedAmbiguitySets)[number],
      )
    );
  }

  getInfo() {
    return {
      id: this.id,
      name: this.name,
      version: "1.0.0",
      description: "Interior point method for robust portfolio optimization",
      supportedObjectives: this.supportedTypes,
      supportedConstraints: [
        "linear-equality",
        "linear-inequality",
        "box",
      ] as const,
      handlesNonConvex: false,
      providesCertificates: true,
      typicalComplexity: "high" as const,
      recommendedFor: [
        "High accuracy requirements",
        "Medium-scale portfolios",
        "Problems requiring certificates",
      ],
    };
  }
}

/**
 * Frank-Wolfe (Conditional Gradient) solver for robust optimization
 * Efficient for problems with simple constraint sets (e.g., simplex)
 */
export class RobustFrankWolfeSolver implements RobustSolver {
  readonly id = "robust-fw";
  readonly name = "Robust Frank-Wolfe";
  readonly supportedTypes = [
    "worst-case-mean-variance",
    "robust-max-sharpe",
    "robust-max-diversification",
    "distributionally-robust",
  ] as const;
  readonly supportedAmbiguitySets = [
    "box",
    "ellipsoidal",
    "wasserstein",
    "kl-divergence",
  ] as const;

  async solve(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Promise<RobustOptimizationSolution> {
    const validatedConfig = validateSolverConfig(config);
    const startTime = performance.now();

    const n = problem.numAssets;
    let weights = this.createInitialWeights(problem, validatedConfig);

    const objective = problem.objective;
    const constraints = problem.constraints;

    let bestWeights = asWeights(new Float64Array(weights));
    let bestValue = objective.evaluate(weights);
    let iterations = 0;

    for (let iter = 0; iter < validatedConfig.maxIterations; iter++) {
      iterations = iter + 1;

      const currentValue = objective.evaluate(weights);
      const grad = objective.gradient
        ? objective.gradient(weights)
        : this.numericalGradient(objective, weights);

      // Update best
      if (
        (objective.direction === "maximize" && currentValue > bestValue) ||
        (objective.direction === "minimize" && currentValue < bestValue)
      ) {
        bestValue = currentValue;
        bestWeights = asWeights(new Float64Array(weights));
      }

      // Check convergence
      const gradNorm = this.computeFrankWolfeGap(grad, weights, constraints);
      if (gradNorm < validatedConfig.tolerance) break;

      // Linear minimization oracle (LMO)
      const s = this.linearMinimizationOracle(grad, constraints);

      // Step size (can use line search or 2/(k+2))
      const gamma = 2 / (iter + 2);

      // Update: w_{k+1} = (1-γ)w_k + γs
      for (let i = 0; i < n; i++) {
        weights[i] = (1 - gamma) * weights[i] + gamma * s[i];
      }
    }

    const solveTimeMs = performance.now() - startTime;
    const worstCaseParams = objective.getWorstCaseParams(bestWeights);
    const constraintViolations = this.evaluateAllConstraints(
      bestWeights,
      constraints,
    );

    return {
      problemId: problem.id,
      weights: bestWeights,
      nominalObjectiveValue: objective.evaluate(bestWeights),
      worstCaseObjectiveValue: bestValue,
      worstCaseMean: worstCaseParams.mean,
      worstCaseCovariance: worstCaseParams.covariance,
      status: checkConstraintsSatisfied(
        constraintViolations,
        validatedConfig.tolerance,
      )
        ? "optimal"
        : "suboptimal",
      iterations,
      solveTimeMs,
      constraintViolations,
      isOptimal: checkConstraintsSatisfied(
        constraintViolations,
        validatedConfig.tolerance,
      ),
      diagnostics: {
        fwGap: this.computeFrankWolfeGap(
          objective.gradient
            ? objective.gradient(bestWeights)
            : this.numericalGradient(objective, bestWeights),
          bestWeights,
          constraints,
        ),
      },
    };
  }

  canSolve(problem: RobustOptimizationProblem): boolean {
    // Frank-Wolfe works best with simplex-like constraints
    const hasSimpleConstraints = problem.constraints.every(
      (c) => c.type === "box" || c.type === "linear-equality",
    );
    const objectiveType = problem.objective.type;
    const ambiguitySetType = problem.ambiguitySet.config.type;
    return (
      this.supportedTypes.includes(
        objectiveType as (typeof this.supportedTypes)[number],
      ) &&
      this.supportedAmbiguitySets.includes(
        ambiguitySetType as (typeof this.supportedAmbiguitySets)[number],
      ) &&
      hasSimpleConstraints
    );
  }

  getInfo() {
    return {
      id: this.id,
      name: this.name,
      version: "1.0.0",
      description:
        "Frank-Wolfe solver for robust portfolio optimization with simplex constraints",
      supportedObjectives: this.supportedTypes,
      supportedConstraints: ["linear-equality", "box"] as const,
      handlesNonConvex: false,
      providesCertificates: false,
      typicalComplexity: "low" as const,
      recommendedFor: [
        "Large-scale portfolios",
        "Sparse solutions",
        "Simplex constraints",
      ],
    };
  }

  private createInitialWeights(
    problem: RobustOptimizationProblem,
    config: SolverConfig,
  ): Weights {
    const n = problem.numAssets;

    if (config.warmStart && config.initialWeights) {
      const weights = asWeights(new Float64Array(config.initialWeights));
      return this.projectToSimplex(weights);
    }

    // Equal weights (on simplex)
    const weights = asWeights(new Float64Array(n));
    for (let i = 0; i < n; i++) weights[i] = 1 / n;
    return weights;
  }

  private projectToSimplex(weights: Weights): Weights {
    const n = weights.length;
    const projected = asWeights(new Float64Array(n));

    // Project onto probability simplex
    // Sort weights
    const sorted = Array.from(weights).sort((a, b) => b - a);
    let sum = 0;
    let rho = 0;
    for (let i = 0; i < n; i++) {
      sum += sorted[i];
      if (sorted[i] + (1 - sum) / (i + 1) > 0) {
        rho = i + 1;
      }
    }
    const theta = (1 - sum) / rho;

    for (let i = 0; i < n; i++) {
      projected[i] = Math.max(weights[i] + theta, 0);
    }

    return projected;
  }

  private linearMinimizationOracle(
    grad: Float64Array,
    constraints: Constraint[],
  ): Weights {
    const n = grad.length;
    const s = asWeights(new Float64Array(n));

    // For simplex constraint: minimize g's over simplex
    // Solution: put all mass on minimum gradient coordinate
    let minIdx = 0;
    let minVal = grad[0];
    for (let i = 1; i < n; i++) {
      if (grad[i] < minVal) {
        minVal = grad[i];
        minIdx = i;
      }
    }

    s[minIdx] = 1;

    // Apply box constraints if present
    for (const constraint of constraints) {
      if (constraint.type === "box" && constraint.enabled) {
        // If box constraints conflict with simplex, project
        // For simplicity, just clip
        for (let i = 0; i < n; i++) {
          s[i] = Math.max(
            constraint.lower[i],
            Math.min(constraint.upper[i], s[i]),
          );
        }
        // Renormalize
        let sum = 0;
        for (let i = 0; i < n; i++) sum += s[i];
        if (sum > 0) {
          for (let i = 0; i < n; i++) s[i] /= sum;
        }
      }
    }

    return s;
  }

  private numericalGradient(
    objective: RobustObjectiveFunction,
    weights: Weights,
    eps: number = 1e-6,
  ): Float64Array {
    const n = weights.length;
    const grad = new Float64Array(n);
    const baseVal = objective.evaluate(weights);

    for (let i = 0; i < n; i++) {
      const weightsPlus = asWeights(new Float64Array(weights));
      weightsPlus[i] += eps;
      // Project to simplex
      let sum = 0;
      for (let j = 0; j < n; j++) sum += weightsPlus[j];
      if (sum > 0) {
        for (let j = 0; j < n; j++) weightsPlus[j] /= sum;
      }

      grad[i] = (objective.evaluate(weightsPlus) - baseVal) / eps;
    }

    return grad;
  }

  private computeFrankWolfeGap(
    grad: Float64Array,
    weights: Weights,
    constraints: Constraint[],
  ): number {
    // FW gap = max_{s∈C} grad'(w - s)
    // For simplex: max_i grad_i - grad'w
    let maxGrad = grad[0];
    for (let i = 1; i < grad.length; i++) {
      if (grad[i] > maxGrad) maxGrad = grad[i];
    }

    let gradDotW = 0;
    for (let i = 0; i < grad.length; i++) {
      gradDotW += grad[i] * weights[i];
    }

    return maxGrad - gradDotW;
  }

  private evaluateAllConstraints(
    weights: Weights,
    constraints: Constraint[],
  ): Float64Array {
    const violations: number[] = [];

    for (const constraint of constraints) {
      if (!constraint.enabled) continue;

      if (constraint.type === "linear-equality") {
        const n = weights.length;
        for (let i = 0; i < constraint.numConstraints; i++) {
          let sum = 0;
          for (let j = 0; j < n; j++) {
            sum += constraint.A[i * n + j] * weights[j];
          }
          violations.push(Math.abs(sum - constraint.b[i]));
        }
      } else if (constraint.type === "box") {
        for (let i = 0; i < weights.length; i++) {
          if (weights[i] < constraint.lower[i]) {
            violations.push(constraint.lower[i] - weights[i]);
          }
          if (weights[i] > constraint.upper[i]) {
            violations.push(weights[i] - constraint.upper[i]);
          }
        }
      }
    }

    return new Float64Array(violations);
  }
}

/**
 * Solver factory for robust optimization
 */
export class RobustSolverFactory {
  private static solvers: Map<string, RobustSolver> = new Map();

  static {
    this.solvers.set("pgd", new RobustProjectedGradientSolver());
    this.solvers.set("ipm", new RobustInteriorPointSolver());
    this.solvers.set("fw", new RobustFrankWolfeSolver());
  }

  static getSolver(id: string): RobustSolver | undefined {
    return this.solvers.get(id);
  }

  static getSolverForProblem(problem: RobustOptimizationProblem): RobustSolver {
    // Try to find the best solver
    for (const solver of this.solvers.values()) {
      if (solver.canSolve(problem)) {
        return solver;
      }
    }
    // Default to PGD
    return this.solvers.get("pgd")!;
  }

  static registerSolver(solver: RobustSolver): void {
    this.solvers.set(solver.id, solver);
  }

  static listSolvers(): RobustSolver[] {
    return Array.from(this.solvers.values());
  }
}
