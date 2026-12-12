import { describe, expect, it } from "vitest";
import {
  buildAssetCovarianceMatrix,
  computeExpectedAssetReturns,
  computeFactorExposures,
  computeTransactionCost,
  decomposePortfolioRisk,
  DEFAULT_RISK_PREMIA_CONFIG,
  estimateFactorModelFromReturns,
  RiskPremiaOptimizer,
  runRiskPremiaBacktest,
  standardizeFactorScores,
  type ExpectedReturns,
  type FactorCovariance,
  type FactorLoadings,
  type FactorModel,
  type IdiosyncraticVariance,
} from "../index";

function makeTestFactorModel(): FactorModel {
  // 4 assets, 3 factors (Value, Momentum, Quality)
  return {
    factorNames: ["Value", "Momentum", "Quality"],
    loadings: new Float64Array([
      1.2, 0.2, 0.5,
      0.3, 1.3, 0.2,
      0.4, 0.1, 1.4,
      0.8, 0.8, 0.4,
    ]) as FactorLoadings,
    factorCovariance: new Float64Array([
      0.04, 0.005, 0.002,
      0.005, 0.05, 0.001,
      0.002, 0.001, 0.03,
    ]) as unknown as FactorCovariance,
    idiosyncraticVariance: new Float64Array([0.01, 0.015, 0.012, 0.01]) as IdiosyncraticVariance,
    factorReturns: new Float64Array([0.05, 0.06, 0.04]) as unknown as ExpectedReturns,
    numFactors: 3,
    numAssets: 4,
  };
}

describe("Alternative Risk Premia", () => {
  it("builds factor covariance, decomposes portfolio risk, and standardizes scores", () => {
    const model = makeTestFactorModel();
    const cov = buildAssetCovarianceMatrix(model);
    expect(cov.length).toBe(16);
    // Diagonal entries must be positive and symmetric
    expect(cov[0]).toBeGreaterThan(0);
    expect(cov[1]).toBeCloseTo(cov[4]!, 12);

    const w = [0.25, 0.25, 0.25, 0.25];
    const decomp = decomposePortfolioRisk(w, model);
    expect(decomp.totalRisk).toBeGreaterThan(0);
    expect(decomp.totalRisk ** 2).toBeCloseTo(
      decomp.systematicRisk ** 2 + decomp.idiosyncraticRisk ** 2,
      10,
    );
    expect(decomp.factorExposures).toHaveLength(3);

    const z = standardizeFactorScores([10, 20, 30, 40]);
    const meanZ = z.reduce((a, b) => a + b, 0) / z.length;
    expect(meanZ).toBeCloseTo(0, 10);
  });

  it("optimizes multi-factor, risk-parity, min-variance, and max-diversification strategies", () => {
    const model = makeTestFactorModel();
    const optimizer = new RiskPremiaOptimizer();

    const mf = optimizer.optimize({
      ...DEFAULT_RISK_PREMIA_CONFIG,
      strategy: "multi-factor",
      factorModel: model,
      targetExposures: [0.8, 0.6, 0.7],
      constraints: { longOnly: true, maxWeight: 0.6 },
    });
    const sumW = mf.weights.reduce((a, b) => a + b, 0);
    expect(sumW).toBeCloseTo(1.0, 6);
    expect(mf.weights.every((x) => x >= 0 && x <= 0.6 + 1e-6)).toBe(true);
    expect(mf.expectedRisk).toBeGreaterThan(0);

    const rp = optimizer.optimize({
      ...DEFAULT_RISK_PREMIA_CONFIG,
      strategy: "risk-parity",
      factorModel: model,
    });
    expect(rp.weights.reduce((a, b) => a + b, 0)).toBeCloseTo(1.0, 6);

    const mv = optimizer.optimize({
      ...DEFAULT_RISK_PREMIA_CONFIG,
      strategy: "minimum-variance",
      factorModel: model,
    });
    expect(mv.expectedRisk).toBeLessThanOrEqual(rp.expectedRisk + 1e-4);

    const md = optimizer.optimize({
      ...DEFAULT_RISK_PREMIA_CONFIG,
      strategy: "maximum-diversification",
      factorModel: model,
    });
    expect(md.weights.reduce((a, b) => a + b, 0)).toBeCloseTo(1.0, 6);
  });

  it("enforces ESG exclusions, turnover limits, and applies factor timing signals", () => {
    const model = makeTestFactorModel();
    const optimizer = new RiskPremiaOptimizer();

    const res = optimizer.optimize(
      {
        ...DEFAULT_RISK_PREMIA_CONFIG,
        strategy: "factor-tilt",
        factorModel: model,
        targetExposures: [1.0, 0.2, 0.2],
        constraints: {
          longOnly: true,
          esgConstraints: { minEsgScore: 50, excludedAssets: ["COAL_CORP"] },
          maxTurnover: 0.25,
        },
      },
      [0, 0.34, 0.33, 0.33],
      [
        {
          factor: "Value",
          expectedReturn: 0.04,
          signalStrength: 1.0,
          confidence: 0.9,
          type: "value",
        },
      ],
      ["COAL_CORP", "TECH_A", "HEALTH_B", "FIN_C"],
    );

    expect(res.weights[0]).toBe(0);
    expect(res.turnover).toBeLessThanOrEqual(0.25 + 1e-6);

    const muNoSignal = computeExpectedAssetReturns(model);
    const muWithSignal = computeExpectedAssetReturns(model, [
      {
        factor: "Value",
        expectedReturn: 0.05,
        signalStrength: 1.0,
        confidence: 1.0,
        type: "value",
      },
    ]);
    expect(muWithSignal[0]!).toBeGreaterThan(muNoSignal[0]!);

    const tc = computeTransactionCost(
      [0.5, 0.5, 0, 0],
      [0.25, 0.25, 0.25, 0.25],
      { type: "linear", linearCostBps: 10 },
    );
    expect(tc.turnover).toBeCloseTo(0.5, 6);
    expect(tc.cost).toBeCloseTo(0.001, 6);
  });

  it("estimates factor model via OLS and runs rolling risk premia backtest", () => {
    const T = 60;
    const factorReturns: number[][] = [];
    const assetReturns: number[][] = [];

    for (let t = 0; t < T; t++) {
      const f1 = 0.001 + 0.01 * Math.sin(t * 0.2);
      const f2 = 0.0008 + 0.012 * Math.cos(t * 0.3);
      factorReturns.push([f1, f2]);
      assetReturns.push([
        1.1 * f1 + 0.2 * f2 + 0.0005 * Math.sin(t),
        0.2 * f1 + 1.2 * f2 + 0.0005 * Math.cos(t),
        0.6 * f1 + 0.6 * f2 - 0.0003 * Math.sin(t),
      ]);
    }

    const est = estimateFactorModelFromReturns(
      assetReturns,
      factorReturns,
      ["Value", "Momentum"],
    );
    expect(est.numAssets).toBe(3);
    expect(est.numFactors).toBe(2);
    expect(est.loadings[0]).toBeCloseTo(1.1, 1);

    const bt = runRiskPremiaBacktest(
      {
        ...DEFAULT_RISK_PREMIA_CONFIG,
        strategy: "multi-factor",
        factorModel: est,
        targetExposures: [0.7, 0.7],
        rebalanceFrequency: 10,
        estimationWindow: 20,
      },
      assetReturns,
      factorReturns,
    );

    expect(bt.rebalanceDates.length).toBeGreaterThan(1);
    expect(bt.periodReturns.length).toBe(T - 20);
    expect(bt.cumulativeWealth.length).toBe(T - 20 + 1);
    expect(Number.isFinite(bt.metrics.sharpeRatio)).toBe(true);
    expect(bt.metrics.totalTransactionCosts).toBeGreaterThanOrEqual(0);
  });
});
