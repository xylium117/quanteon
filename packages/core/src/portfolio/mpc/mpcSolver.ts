/**
 * Model Predictive Control (MPC) Solver for Portfolio Optimization
 * Implements receding horizon control for dynamic portfolio allocation
 */

import type {
  Weights,
  CovarianceMatrix,
  ExpectedReturns,
  MPCConfig,
  MPCResult,
  RollingMPCResult,
  TransactionCostConfig,
  MultiPeriodConfig,
} from "./mpcTypes";
import {
  asWeights,
  asCovarianceMatrix,
  asExpectedReturns,
} from "../../utils/linearAlgebra";
import { computeTransactionCosts } from "./transactionCosts";
import { multiPeriodOptimize } from "./multiPeriod";
import { solveQP } from "../../utils/optimizationSolvers";

/**
 * MPC Controller for portfolio optimization
 */
export class MPCController {
  config: MPCConfig;
  nAssets: number;
  currentWeights: Weights;
  currentStep: number;

  constructor(config: MPCConfig) {
    this.config = config;
    this.nAssets = config.currentWeights.length;
    this.currentWeights = config.currentWeights;
    this.currentStep = 0;
  }

  /**
   * Solve one MPC step (receding horizon)
   */
  solve(): MPCResult {
    const { predictionHorizon, controlHorizon, currentWeights } = this.config;
    const n = this.nAssets;

    // Build multi-period config for the prediction horizon
    const mpConfig: MultiPeriodConfig = {
      horizon: predictionHorizon,
      rebalanceFrequency: 1,
      initialWeights: currentWeights,
      expectedReturns: this.config.expectedReturnsForecast.slice(
        0,
        predictionHorizon,
      ),
      covariances: this.config.covarianceForecast.slice(0, predictionHorizon),
      riskAversion: this.config.riskAversion,
      transactionCosts: this.config.transactionCosts,
      constraints: this.config.constraints,
      terminalPenalty: this.config.terminalWeight ?? 0.1,
      allowShort: this.config.constraints?.longOnly !== true,
    };

    // Solve multi-period problem
    const mpResult = multiPeriodOptimize(mpConfig);

    // Extract recommended weights (first period of solution)
    const recommendedWeights = mpResult.weightsTrajectory[0];

    // Extract planned trajectory
    const plannedTrajectory = mpResult.weightsTrajectory.slice(
      0,
      controlHorizon,
    );

    // Expected returns and risks along trajectory
    const expectedReturns = mpResult.periodResults
      .slice(0, controlHorizon)
      .map((p) => p.portfolioReturn);
    const expectedRisks = mpResult.periodResults
      .slice(0, controlHorizon)
      .map((p) => p.portfolioRisk);

    // Expected transaction costs
    const expectedTransactionCosts = mpResult.periodResults
      .slice(0, controlHorizon)
      .map((p) => p.transactionCosts);

    return {
      recommendedWeights,
      plannedTrajectory,
      expectedReturns,
      expectedRisks,
      expectedTransactionCosts,
      objectiveValue: mpResult.solverStats.finalObjective,
      solverStats: {
        iterations: mpResult.solverStats.iterations,
        converged: mpResult.solverStats.converged,
        solveTimeMs: mpResult.solverStats.solveTimeMs,
      },
    };
  }

  /**
   * Update controller with new state and forecasts
   */
  update(
    newWeights: Weights,
    expectedReturnsForecast: ExpectedReturns[],
    covarianceForecast: CovarianceMatrix[],
  ): void {
    this.currentWeights = newWeights;
    this.config.currentWeights = newWeights;
    this.config.expectedReturnsForecast = expectedReturnsForecast;
    this.config.covarianceForecast = covarianceForecast;
    this.currentStep++;
  }

  /**
   * Get current state
   */
  getState(): { weights: Weights; step: number } {
    return {
      weights: this.currentWeights,
      step: this.currentStep,
    };
  }
}

/**
 * Run rolling MPC backtest
 */
export function runRollingMPC(
  initialWeights: Weights,
  returns: Float64Array,
  nAssets: number,
  config: MPCConfig,
  estimationWindow: number = 60,
  rebalanceFrequency: number = 5,
): RollingMPCResult {
  const nPeriods = Math.floor(returns.length / nAssets);
  const nRebalances = Math.floor(
    (nPeriods - estimationWindow) / rebalanceFrequency,
  );

  const rebalancePeriods: number[] = [];
  const rebalanceWeights: Weights[] = [];
  const periodReturns: number[] = [];
  const rebalanceCosts: number[] = [];
  const rebalanceTurnover: number[] = [];
  const cumulativeWealth: number[] = [];

  let currentWeights = initialWeights;
  let wealth = 1.0;
  cumulativeWealth.push(wealth);

  // MPC controller
  const controller = new MPCController({
    ...config,
    currentWeights: initialWeights,
    rebalanceFrequency,
  });

  for (let rb = 0; rb < nRebalances; rb++) {
    const periodStart = rb * rebalanceFrequency + estimationWindow;
    const periodEnd = periodStart + rebalanceFrequency;

    if (periodEnd >= nPeriods) break;

    // Estimate expected returns and covariance from historical data
    const lookbackStart = Math.max(0, periodStart - estimationWindow);
    const lookbackEnd = periodStart;

    const expectedReturnsForecast: ExpectedReturns[] = [];
    const covarianceForecast: CovarianceMatrix[] = [];

    // Estimate for prediction horizon
    for (let h = 0; h < config.predictionHorizon; h++) {
      const estPeriod = periodStart + h;
      if (estPeriod >= nPeriods) break;

      // Sample mean
      const mu = new Float64Array(nAssets);
      for (let i = 0; i < nAssets; i++) {
        let sum = 0;
        for (let l = lookbackStart; l < lookbackEnd; l++) {
          sum += returns[l * nAssets + i];
        }
        mu[i] = sum / (lookbackEnd - lookbackStart);
      }
      expectedReturnsForecast.push(asExpectedReturns(mu));

      // Sample covariance
      const Sigma = new Float64Array(nAssets * nAssets);
      for (let i = 0; i < nAssets; i++) {
        for (let j = 0; j < nAssets; j++) {
          let cov = 0;
          for (let l = lookbackStart; l < lookbackEnd; l++) {
            const ri = returns[l * nAssets + i] - mu[i];
            const rj = returns[l * nAssets + j] - mu[j];
            cov += ri * rj;
          }
          Sigma[i * nAssets + j] = cov / (lookbackEnd - lookbackStart - 1);
        }
      }
      covarianceForecast.push(asCovarianceMatrix(Sigma));
    }

    // Update controller with new forecasts
    controller.update(
      currentWeights,
      expectedReturnsForecast,
      covarianceForecast,
    );

    // Solve MPC
    const mpcResult = controller.solve();
    const newWeights = mpcResult.recommendedWeights;

    // Compute actual returns for the rebalance period
    let periodReturn = 0;
    for (let t = periodStart; t < periodEnd; t++) {
      for (let i = 0; i < nAssets; i++) {
        periodReturn += currentWeights[i] * returns[t * nAssets + i];
      }
    }
    periodReturns.push(periodReturn);

    // Transaction costs for rebalancing
    const tcCost = computeTransactionCosts(
      currentWeights,
      newWeights,
      config.transactionCosts,
    );
    rebalanceCosts.push(tcCost);

    // Turnover
    let turnover = 0;
    for (let i = 0; i < nAssets; i++) {
      turnover += Math.abs(newWeights[i] - currentWeights[i]);
    }
    rebalanceTurnover.push(turnover);

    // Update wealth (net of costs)
    wealth *= 1 + periodReturn - tcCost;
    cumulativeWealth.push(wealth);

    // Record
    rebalancePeriods.push(periodStart);
    rebalanceWeights.push(newWeights);

    // Update current weights for next period
    currentWeights = newWeights;
  }

  // Compute performance metrics
  const metrics = computePerformanceMetrics(
    periodReturns,
    rebalanceCosts,
    rebalanceTurnover,
    cumulativeWealth,
  );

  return {
    rebalancePeriods,
    rebalanceWeights,
    periodReturns,
    rebalanceCosts,
    rebalanceTurnover,
    cumulativeWealth,
    metrics,
  };
}

/**
 * Compute performance metrics from backtest results
 */
function computePerformanceMetrics(
  periodReturns: number[],
  rebalanceCosts: number[],
  rebalanceTurnover: number[],
  cumulativeWealth: number[],
): RollingMPCResult["metrics"] {
  const netReturns = periodReturns.map((r, i) => r - rebalanceCosts[i]);
  const n = netReturns.length;

  if (n === 0) {
    return {
      annualizedReturn: 0,
      annualizedVolatility: 0,
      sharpeRatio: 0,
      maxDrawdown: 0,
      calmarRatio: 0,
      totalTransactionCosts: 0,
      totalTurnover: 0,
      hitRate: 0,
    };
  }

  // Annualized return (assuming 252 trading days, rebalanceFrequency periods per year)
  const totalReturn = cumulativeWealth[cumulativeWealth.length - 1] - 1;
  const annualizedReturn = totalReturn * (252 / n);

  // Annualized volatility
  const meanReturn = netReturns.reduce((a, b) => a + b, 0) / n;
  const variance =
    netReturns.reduce((a, b) => a + (b - meanReturn) ** 2, 0) / n;
  const annualizedVolatility = Math.sqrt(variance * 252);

  // Sharpe ratio
  const sharpeRatio =
    annualizedVolatility > 0 ? annualizedReturn / annualizedVolatility : 0;

  // Max drawdown
  let peak = 1;
  let maxDD = 0;
  for (const w of cumulativeWealth) {
    if (w > peak) peak = w;
    const dd = (peak - w) / peak;
    if (dd > maxDD) maxDD = dd;
  }

  // Calmar ratio
  const calmarRatio = maxDD > 0 ? annualizedReturn / maxDD : 0;

  // Total costs and turnover
  const totalTransactionCosts = rebalanceCosts.reduce((a, b) => a + b, 0);
  const totalTurnover = rebalanceTurnover.reduce((a, b) => a + b, 0);

  // Hit rate (percentage of positive net returns)
  const positivePeriods = netReturns.filter((r) => r > 0).length;
  const hitRate = positivePeriods / n;

  return {
    annualizedReturn,
    annualizedVolatility,
    sharpeRatio,
    maxDrawdown: maxDD,
    calmarRatio,
    totalTransactionCosts,
    totalTurnover,
    hitRate,
  };
}

/**
 * Sensitivity analysis for MPC solution
 */
export function computeMPCSensitivities(
  config: MPCConfig,
  solution: Weights[],
): {
  wrtReturns: number[][];
  wrtCovariance: number[][][];
} {
  // Compute sensitivities using implicit function theorem
  // d(w*)/d(theta) = -H^-1 * d(grad L)/d(theta)
  // where H is the Hessian of the Lagrangian

  const n = config.currentWeights.length;
  const H = config.predictionHorizon;
  const totalVars = H * n;

  // This is a simplified implementation
  // Full implementation would require computing the Hessian inverse

  const wrtReturns: number[][] = [];
  const wrtCovariance: number[][][] = [];

  // Placeholder - in practice would use automatic differentiation or finite differences
  for (let t = 0; t < H; t++) {
    const sens = new Float64Array(n * n);
    for (let i = 0; i < n; i++) {
      sens[i * n + i] = 1.0 / (config.riskAversion * 0.01); // Approximate
    }
    wrtReturns.push([...sens]);
  }

  for (let t = 0; t < H; t++) {
    const covSens: number[][] = [];
    for (let i = 0; i < n; i++) {
      const row = new Float64Array(n * n);
      for (let j = 0; j < n; j++) {
        row[j * n + i] =
          (-solution[t][i] * solution[t][j]) / config.riskAversion;
      }
      covSens.push([...row]);
    }
    wrtCovariance.push(covSens);
  }

  return { wrtReturns, wrtCovariance };
}

/**
 * Create MPC config with default forecasts
 */
export function createMPCConfig(
  currentWeights: Weights,
  expectedReturns: ExpectedReturns[],
  covariances: CovarianceMatrix[],
  riskAversion: number = 1.0,
  transactionCosts: TransactionCostConfig,
  predictionHorizon: number = 20,
  controlHorizon: number = 5,
): MPCConfig {
  return {
    predictionHorizon,
    controlHorizon,
    rebalanceFrequency: 1,
    currentWeights,
    expectedReturnsForecast: expectedReturns,
    covarianceForecast: covariances,
    riskAversion,
    transactionCosts,
    terminalWeight: 0.1,
    softConstraintPenalties: {
      turnover: 10.0,
      leverage: 100.0,
      factorExposure: 50.0,
    },
    solverOptions: {
      type: "qp",
      maxIterations: 1000,
      tolerance: 1e-6,
      rho: 1.0,
      verbose: false,
    },
  };
}
