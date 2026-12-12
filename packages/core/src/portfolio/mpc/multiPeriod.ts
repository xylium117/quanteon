/**
 * Multi-Period Portfolio Optimization
 * Implements multi-period optimization with transaction costs using various solvers
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  MultiPeriodConfig,
  MultiPeriodResult,
  PeriodResult,
  TransactionCostConfig,
} from "./mpcTypes";
import {
  asWeights,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";
import { computeTransactionCosts } from "./transactionCosts";
import {
  solveQP,
  solveGradientDescent,
  solveADMM,
} from "../../utils/optimizationSolvers";

/**
 * Multi-period portfolio optimizer
 */
export class MultiPeriodOptimizer {
  config: MultiPeriodConfig;
  nAssets: number;

  constructor(config: MultiPeriodConfig) {
    this.config = config;
    this.nAssets = config.initialWeights.length;
  }

  /**
   * Solve multi-period optimization problem
   */
  solve(): MultiPeriodResult {
    const { horizon, initialWeights, expectedReturns, covariances } =
      this.config;
    const n = this.nAssets;

    // Validate inputs
    if (expectedReturns.length !== horizon || covariances.length !== horizon) {
      throw new Error(
        "Expected returns and covariances must match horizon length",
      );
    }

    // Build the large-scale QP problem
    // Variables: weights for each period [horizon x nAssets]
    // Total variables = horizon * n

    const totalVars = horizon * n;

    // Objective: maximize sum of (w_t' * mu_t - 0.5 * lambda * w_t' * Sigma_t * w_t) - transaction costs
    // Quadratic term
    const H = new Float64Array(totalVars * totalVars);
    const f = new Float64Array(totalVars);

    // Build quadratic and linear terms
    for (let t = 0; t < horizon; t++) {
      const mu = expectedReturns[t];
      const Sigma = covariances[t];
      const baseIdx = t * n;

      // Quadratic term: -0.5 * lambda * w' * Sigma * w
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          H[(baseIdx + i) * totalVars + (baseIdx + j)] =
            -this.config.riskAversion * Sigma[i * n + j];
        }
      }

      // Linear term: w' * mu
      for (let i = 0; i < n; i++) {
        f[baseIdx + i] = mu[i];
      }
    }

    // Transaction cost terms (quadratic approximation for linear costs)
    // For linear costs: cost = c * |w_t - w_{t-1}|
    // We approximate |x| with sqrt(x^2 + epsilon) or use auxiliary variables
    // Here we use a quadratic approximation: c * (w_t - w_{t-1})^2 / (2 * epsilon)
    const tcConfig = this.config.transactionCosts;
    const linearCost = tcConfig.linearCostBps ?? 10;
    const costCoeff = linearCost / 10000; // Convert bps to decimal

    // Add transaction cost quadratic terms
    // For t > 0: cost = costCoeff * sum(|w_t - w_{t-1}|)
    // Approximated as: costCoeff * sum((w_t - w_{t-1})^2) / (2 * eps)
    const eps = 1e-4;
    for (let t = 1; t < horizon; t++) {
      const prevIdx = (t - 1) * n;
      const currIdx = t * n;

      for (let i = 0; i < n; i++) {
        // (w_t,i - w_{t-1},i)^2 = w_t,i^2 - 2*w_t,i*w_{t-1},i + w_{t-1},i^2
        const coeff = costCoeff / eps;
        H[(currIdx + i) * totalVars + (currIdx + i)] += coeff;
        H[(prevIdx + i) * totalVars + (prevIdx + i)] += coeff;
        H[(currIdx + i) * totalVars + (prevIdx + i)] -= coeff;
        H[(prevIdx + i) * totalVars + (currIdx + i)] -= coeff;
      }
    }

    // Terminal penalty
    if (this.config.targetWeights && this.config.terminalPenalty) {
      const terminalIdx = (horizon - 1) * n;
      const penalty = this.config.terminalPenalty;
      for (let i = 0; i < n; i++) {
        H[(terminalIdx + i) * totalVars + (terminalIdx + i)] += 2 * penalty;
        f[terminalIdx + i] -= 2 * penalty * this.config.targetWeights[i];
      }
    }

    // Constraints
    // 1. Budget constraint: sum(w_t) = 1 (or <= 1 if leverage allowed)
    // 2. Long-only: w_t >= 0
    // 3. Max weight: w_t <= maxWeight
    // 4. Turnover constraint: sum(|w_t - w_{t-1}|) <= maxTurnover
    // 5. Factor exposure limits

    const constraints = this.buildConstraints(horizon, n);

    // Solve QP
    const solverType = this.config.solverOptions?.type ?? "qp";
    let solution: Float64Array;

    switch (solverType) {
      case "qp":
        solution = solveQP(H, f, constraints, totalVars);
        break;
      case "grad":
        solution = solveGradientDescent(H, f, constraints, totalVars, {
          maxIterations: this.config.solverOptions?.maxIterations ?? 1000,
          tolerance: this.config.solverOptions?.tolerance ?? 1e-6,
        });
        break;
      case "admm":
        solution = solveADMM(H, f, constraints, totalVars, {
          maxIterations: this.config.solverOptions?.maxIterations ?? 1000,
          tolerance: this.config.solverOptions?.tolerance ?? 1e-6,
          rho: this.config.solverOptions?.rho ?? 1.0,
        });
        break;
      default:
        solution = solveQP(H, f, constraints, totalVars);
    }

    // Extract weights trajectory
    const weightsTrajectory: Weights[] = [];
    for (let t = 0; t < horizon; t++) {
      const baseIdx = t * n;
      const weights = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        weights[i] = solution[baseIdx + i];
      }
      weightsTrajectory.push(asWeights(weights));
    }

    // Compute period results
    const periodResults: PeriodResult[] = [];
    let totalReturn = 0;
    let totalCosts = 0;
    let totalTurnover = 0;
    let prevWeights = initialWeights;

    for (let t = 0; t < horizon; t++) {
      const weights = weightsTrajectory[t];
      const mu = expectedReturns[t];
      const Sigma = covariances[t];

      // Portfolio return
      let portReturn = 0;
      for (let i = 0; i < n; i++) {
        portReturn += weights[i] * mu[i];
      }

      // Portfolio risk
      let portRisk = 0;
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) {
          portRisk += weights[i] * weights[j] * Sigma[i * n + j];
        }
      }

      // Transaction costs
      const costs = computeTransactionCosts(
        prevWeights,
        weights,
        this.config.transactionCosts,
      );

      // Turnover
      let turnover = 0;
      for (let i = 0; i < n; i++) {
        turnover += Math.abs(weights[i] - prevWeights[i]);
      }

      // Risk contributions
      const riskContrib = new Float64Array(n);
      for (let i = 0; i < n; i++) {
        let mrc = 0;
        for (let j = 0; j < n; j++) {
          mrc += Sigma[i * n + j] * weights[j];
        }
        riskContrib[i] = weights[i] * mrc;
      }

      periodResults.push({
        period: t,
        weights,
        portfolioReturn: portReturn,
        portfolioRisk: portRisk,
        transactionCosts: costs,
        turnover,
        riskContributions: asWeights(riskContrib),
      });

      totalReturn += portReturn;
      totalCosts += costs;
      totalTurnover += turnover;
      prevWeights = weights;
    }

    // Compute Sharpe ratio
    const returns = periodResults.map(
      (p) => p.portfolioReturn - p.transactionCosts,
    );
    const meanReturn = returns.reduce((a, b) => a + b, 0) / horizon;
    const returnVariance =
      returns.reduce((a, b) => a + (b - meanReturn) ** 2, 0) / horizon;
    const sharpeRatio =
      returnVariance > 0 ? meanReturn / Math.sqrt(returnVariance) : 0;

    // Compute max drawdown
    let peak = 1;
    let maxDD = 0;
    let wealth = 1;
    for (const r of returns) {
      wealth *= 1 + r;
      if (wealth > peak) peak = wealth;
      const dd = (peak - wealth) / peak;
      if (dd > maxDD) maxDD = dd;
    }

    return {
      weightsTrajectory,
      periodResults,
      totalReturn,
      totalTransactionCosts: totalCosts,
      totalTurnover,
      sharpeRatio,
      maxDrawdown: maxDD,
      terminalWeights: weightsTrajectory[horizon - 1],
      solverStats: {
        iterations: 0, // Would be returned by solver
        converged: true,
        solveTimeMs: 0,
        finalObjective: 0,
      },
    };
  }

  /**
   * Build constraint matrices for QP solver
   */
  private buildConstraints(
    horizon: number,
    n: number,
  ): {
    Aeq: Float64Array;
    beq: Float64Array;
    Aineq: Float64Array;
    bineq: Float64Array;
    lb: Float64Array;
    ub: Float64Array;
  } {
    const totalVars = horizon * n;
    const cons = this.config.constraints;

    // Equality constraints: budget constraint for each period
    const nEq = horizon;
    const Aeq = new Float64Array(nEq * totalVars);
    const beq = new Float64Array(nEq).fill(1);

    for (let t = 0; t < horizon; t++) {
      const baseIdx = t * n;
      for (let i = 0; i < n; i++) {
        Aeq[t * totalVars + baseIdx + i] = 1;
      }
    }

    // Inequality constraints
    const ineqConstraints: Array<{ A: Float64Array; b: number }> = [];

    // Max weight constraints
    if (cons?.maxWeight) {
      for (let t = 0; t < horizon; t++) {
        const baseIdx = t * n;
        for (let i = 0; i < n; i++) {
          const A = new Float64Array(totalVars);
          A[baseIdx + i] = 1;
          ineqConstraints.push({ A, b: cons.maxWeight });
        }
      }
    }

    // Turnover constraints
    if (cons?.maxTurnover) {
      for (let t = 1; t < horizon; t++) {
        const prevIdx = (t - 1) * n;
        const currIdx = t * n;
        for (let i = 0; i < n; i++) {
          // |w_t,i - w_{t-1},i| <= maxTurnover (approximated with two linear constraints)
          // w_t,i - w_{t-1},i <= maxTurnover
          const A1 = new Float64Array(totalVars);
          A1[currIdx + i] = 1;
          A1[prevIdx + i] = -1;
          ineqConstraints.push({ A: A1, b: cons.maxTurnover });

          // w_{t-1},i - w_t,i <= maxTurnover
          const A2 = new Float64Array(totalVars);
          A2[currIdx + i] = -1;
          A2[prevIdx + i] = 1;
          ineqConstraints.push({ A: A2, b: cons.maxTurnover });
        }
      }
    }

    // Factor exposure constraints
    if (cons?.factorExposureLimits && cons?.factorLoadings) {
      const nFactors = cons.factorExposureLimits.length;
      for (let t = 0; t < horizon; t++) {
        const baseIdx = t * n;
        for (let f = 0; f < nFactors; f++) {
          // Factor exposure = sum(w_i * beta_i,f)
          // Lower bound
          const A_lower = new Float64Array(totalVars);
          const A_upper = new Float64Array(totalVars);
          for (let i = 0; i < n; i++) {
            const beta = cons.factorLoadings[i][f];
            A_lower[baseIdx + i] = -beta;
            A_upper[baseIdx + i] = beta;
          }
          ineqConstraints.push({
            A: A_lower,
            b: -cons.factorExposureLimits[f][0],
          });
          ineqConstraints.push({
            A: A_upper,
            b: cons.factorExposureLimits[f][1],
          });
        }
      }
    }

    // Combine inequality constraints
    const nIneq = ineqConstraints.length;
    const Aineq = new Float64Array(nIneq * totalVars);
    const bineq = new Float64Array(nIneq);

    for (let i = 0; i < nIneq; i++) {
      Aineq.set(ineqConstraints[i].A, i * totalVars);
      bineq[i] = ineqConstraints[i].b;
    }

    // Bounds
    const lb = new Float64Array(totalVars);
    const ub = new Float64Array(totalVars).fill(Infinity);

    if (
      this.config.constraints?.longOnly !== false &&
      this.config.allowShort !== true
    ) {
      lb.fill(0);
    } else {
      lb.fill(-Infinity);
    }

    if (cons?.maxWeight) {
      ub.fill(cons.maxWeight);
    }

    return { Aeq, beq, Aineq, bineq, lb, ub };
  }
}

/**
 * Convenience function for multi-period optimization
 */
export function multiPeriodOptimize(
  config: MultiPeriodConfig,
): MultiPeriodResult {
  const optimizer = new MultiPeriodOptimizer(config);
  return optimizer.solve();
}

/**
 * Rolling multi-period optimization (for backtesting)
 */
export function rollingMultiPeriodOptimize(
  config: MultiPeriodConfig,
  returns: Float64Array,
  nAssets: number,
  lookback: number,
): MultiPeriodResult[] {
  const results: MultiPeriodResult[] = [];
  const nPeriods = returns.length / nAssets - lookback;

  for (let t = 0; t < nPeriods; t += config.rebalanceFrequency) {
    // Estimate expected returns and covariance from lookback window
    const windowStart = t * nAssets;
    const windowEnd = windowStart + lookback * nAssets;
    const windowReturns = returns.slice(windowStart, windowEnd);

    // Simple sample mean and covariance estimation
    const expectedReturns: ExpectedReturns[] = [];
    const covariances: CovarianceMatrix[] = [];

    for (let h = 0; h < config.horizon; h++) {
      const periodStart = (t + h) * nAssets;
      const periodEnd = periodStart + nAssets;
      if (periodEnd > returns.length) break;

      const periodRet = returns.slice(periodStart, periodEnd);
      // Sample mean
      const mu = new Float64Array(nAssets);
      for (let i = 0; i < nAssets; i++) {
        let sum = 0;
        for (let l = 0; l < lookback; l++) {
          sum += windowReturns[l * nAssets + i];
        }
        mu[i] = sum / lookback;
      }
      expectedReturns.push(asExpectedReturns(mu));

      // Sample covariance
      const Sigma = new Float64Array(nAssets * nAssets);
      for (let i = 0; i < nAssets; i++) {
        for (let j = 0; j < nAssets; j++) {
          let cov = 0;
          for (let l = 0; l < lookback; l++) {
            const ri = windowReturns[l * nAssets + i] - mu[i];
            const rj = windowReturns[l * nAssets + j] - mu[j];
            cov += ri * rj;
          }
          Sigma[i * nAssets + j] = cov / (lookback - 1);
        }
      }
      covariances.push(asCovarianceMatrix(Sigma));
    }

    if (expectedReturns.length === config.horizon) {
      const periodConfig: MultiPeriodConfig = {
        ...config,
        initialWeights:
          t === 0 ? config.initialWeights : results[t - 1].terminalWeights,
        expectedReturns,
        covariances,
      };
      results.push(multiPeriodOptimize(periodConfig));
    }
  }

  return results;
}
