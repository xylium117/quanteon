/**
 * Alternative Risk Premia Rolling Backtester
 */

import { estimateFactorModelFromReturns } from "./factorModelBuilder";
import { RiskPremiaOptimizer } from "./riskPremiaOptimizer";
import type {
  FactorTimingSignal,
  RiskPremiaBacktestResult,
  RiskPremiaConfig,
  RiskPremiaMetrics,
  Weights,
} from "./riskPremiaTypes";

export function runRiskPremiaBacktest(
  config: RiskPremiaConfig,
  assetReturnSeries: number[][],
  factorReturnSeries?: number[][],
  signalsByStep?: Map<number, FactorTimingSignal[]>,
  assetNames?: string[],
): RiskPremiaBacktestResult {
  const T = assetReturnSeries.length;
  const N = T > 0 ? assetReturnSeries[0]!.length : config.factorModel.numAssets;
  const rebalFreq = Math.max(1, config.rebalanceFrequency);
  const estWindow = Math.max(10, config.estimationWindow ?? 60);
  const optimizer = new RiskPremiaOptimizer();

  const rebalanceDates: number[] = [];
  const rebalanceWeights: Weights[] = [];
  const periodReturns: number[] = [];
  const rebalanceCosts: number[] = [];
  const rebalanceTurnover: number[] = [];
  const factorExposuresHistory: number[][] = [];
  const cumulativeWealth: number[] = [1.0];

  let currentWeights: Float64Array = new Float64Array(N).fill(N > 0 ? 1 / N : 0);
  let wealth = 1.0;
  let peakWealth = 1.0;
  let maxDrawdown = 0;
  let totalTransactionCosts = 0;
  let totalTurnover = 0;

  const startIdx = factorReturnSeries ? Math.min(estWindow, Math.max(0, T - 1)) : 0;

  for (let t = startIdx; t < T; t++) {
    // Rebalance at startIdx and every rebalFreq steps
    if ((t - startIdx) % rebalFreq === 0) {
      let stepModel = config.factorModel;
      if (factorReturnSeries && t >= estWindow) {
        const assetWindow = assetReturnSeries.slice(t - estWindow, t);
        const factorWindow = factorReturnSeries.slice(t - estWindow, t);
        stepModel = estimateFactorModelFromReturns(
          assetWindow,
          factorWindow,
          [...config.factorModel.factorNames],
        );
      }

      const signals = signalsByStep?.get(t) ?? [];
      const optResult = optimizer.optimize(
        { ...config, factorModel: stepModel },
        currentWeights,
        signals,
        assetNames,
      );

      currentWeights = new Float64Array(optResult.weights);
      rebalanceDates.push(t);
      rebalanceWeights.push(optResult.weights);
      rebalanceCosts.push(optResult.implementationCost);
      rebalanceTurnover.push(optResult.turnover);
      factorExposuresHistory.push(optResult.factorExposures);

      totalTransactionCosts += optResult.implementationCost;
      totalTurnover += optResult.turnover;
      wealth *= Math.max(0, 1 - optResult.implementationCost);
    }

    // Realize period return at step t
    const rets = assetReturnSeries[t]!;
    let portRet = 0;
    for (let i = 0; i < N; i++) {
      portRet += currentWeights[i]! * (rets[i] ?? 0);
    }
    periodReturns.push(portRet);
    wealth *= 1 + portRet;
    cumulativeWealth.push(wealth);

    if (wealth > peakWealth) peakWealth = wealth;
    const dd = peakWealth > 0 ? (peakWealth - wealth) / peakWealth : 0;
    if (dd > maxDrawdown) maxDrawdown = dd;
  }

  const nPeriods = periodReturns.length;
  const meanRet =
    nPeriods > 0
      ? periodReturns.reduce((a, b) => a + b, 0) / nPeriods
      : 0;
  const variance =
    nPeriods > 1
      ? periodReturns.reduce((a, b) => a + (b - meanRet) ** 2, 0) /
        (nPeriods - 1)
      : 0;
  const annualizedReturn =
    nPeriods > 0 ? Math.pow(Math.max(1e-9, wealth), 252 / nPeriods) - 1 : 0;
  const annualizedVolatility = Math.sqrt(variance) * Math.sqrt(252);
  const sharpeRatio =
    annualizedVolatility > 1e-12 ? annualizedReturn / annualizedVolatility : 0;
  const calmarRatio =
    maxDrawdown > 1e-12 ? annualizedReturn / maxDrawdown : 0;
  const hitRate =
    nPeriods > 0
      ? periodReturns.filter((r) => r > 0).length / nPeriods
      : 0;

  const metrics: RiskPremiaMetrics = {
    annualizedReturn,
    annualizedVolatility,
    sharpeRatio,
    maxDrawdown,
    calmarRatio,
    totalTransactionCosts,
    totalTurnover,
    hitRate,
  };

  return {
    rebalanceDates,
    rebalanceWeights,
    periodReturns,
    rebalanceCosts,
    rebalanceTurnover,
    factorExposuresHistory,
    cumulativeWealth,
    metrics,
  };
}
