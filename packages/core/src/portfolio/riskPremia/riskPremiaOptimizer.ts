/**
 * Alternative Risk Premia Portfolio Optimizer
 *
 * Supports factor-tilt, multi-factor, single-factor premia (momentum, value, carry,
 * quality, low-vol), risk-parity / ERC, minimum-variance, and maximum-diversification
 * with transaction cost awareness and constraint projection.
 */

import { computeGlobalMinVarianceWeights } from "../objectives/minVariance";
import { computeRiskParityWeights } from "../objectives/riskParity";
import {
  buildAssetCovarianceMatrix,
  computeExpectedAssetReturns,
  computeFactorExposures,
  decomposePortfolioRisk,
  getLoading,
} from "./factorModelBuilder";
import type {
  CovarianceMatrix,
  FactorModel,
  FactorTimingSignal,
  RiskPremiaConfig,
  RiskPremiaConstraints,
  RiskPremiaResult,
  TransactionCostConfig,
  Weights,
} from "./riskPremiaTypes";

export function computeTransactionCost(
  newWeights: ArrayLike<number>,
  prevWeights: ArrayLike<number>,
  tc: TransactionCostConfig,
  portfolioValue = 1_000_000,
): { cost: number; turnover: number } {
  let turnover = 0;
  for (let i = 0; i < newWeights.length; i++) {
    turnover += Math.abs((newWeights[i] ?? 0) - (prevWeights[i] ?? 0));
  }
  turnover *= 0.5; // one-way turnover

  let cost = 0;
  switch (tc.type) {
    case "linear": {
      const bps = tc.linearCostBps ?? 10;
      cost = turnover * 2 * (bps / 10_000);
      break;
    }
    case "quadratic": {
      const q = tc.quadraticCost ?? 0.01;
      for (let i = 0; i < newWeights.length; i++) {
        const dw = (newWeights[i] ?? 0) - (prevWeights[i] ?? 0);
        cost += q * dw * dw;
      }
      break;
    }
    case "square-root": {
      const coeff = tc.squareRoot?.impactCoeff ?? 0.1;
      const adv = Math.max(1, tc.squareRoot?.dailyVolume ?? 1_000_000);
      for (let i = 0; i < newWeights.length; i++) {
        const dw = Math.abs((newWeights[i] ?? 0) - (prevWeights[i] ?? 0));
        const dollarTrade = dw * portfolioValue;
        cost += dw * coeff * Math.sqrt(dollarTrade / adv);
      }
      break;
    }
    case "almgren-chriss": {
      const perm = tc.almgrenChriss?.permanentImpact ?? 0.0001;
      const temp = tc.almgrenChriss?.temporaryImpact ?? 0.001;
      for (let i = 0; i < newWeights.length; i++) {
        const dw = Math.abs((newWeights[i] ?? 0) - (prevWeights[i] ?? 0));
        cost += perm * dw + temp * dw * dw;
      }
      break;
    }
    case "market-impact": {
      const spreadBps = tc.marketImpact?.spreadBps ?? 5;
      const vol = tc.marketImpact?.volatility ?? 0.02;
      const adv = Math.max(1, tc.marketImpact?.adv ?? 1_000_000);
      for (let i = 0; i < newWeights.length; i++) {
        const dw = Math.abs((newWeights[i] ?? 0) - (prevWeights[i] ?? 0));
        cost +=
          dw * (spreadBps / 20_000) +
          dw * vol * Math.sqrt((dw * portfolioValue) / adv);
      }
      break;
    }
    case "piecewise-linear": {
      const bps = tc.piecewiseLinear?.rates?.[0] ?? 10;
      cost = turnover * 2 * (bps / 10_000);
      break;
    }
  }

  return { cost, turnover };
}

export class RiskPremiaOptimizer {
  optimize(
    config: RiskPremiaConfig,
    prevWeights?: ArrayLike<number>,
    signals: FactorTimingSignal[] = [],
    assetNames?: string[],
  ): RiskPremiaResult {
    const model = config.factorModel;
    const N = model.numAssets;
    if (N === 0) {
      return {
        weights: new Float64Array(0) as unknown as Weights,
        factorExposures: [],
        riskDecomposition: {
          systematicRisk: 0,
          idiosyncraticRisk: 0,
          totalRisk: 0,
          factorContributions: [],
        },
        expectedReturn: 0,
        expectedRisk: 0,
        sharpeRatio: 0,
        implementationCost: 0,
        turnover: 0,
      };
    }

    const w0 = new Float64Array(N);
    if (prevWeights && prevWeights.length === N) {
      for (let i = 0; i < N; i++) w0[i] = prevWeights[i] ?? 0;
    } else {
      w0.fill(1 / N);
    }

    const cov = buildAssetCovarianceMatrix(model);
    const mu = computeExpectedAssetReturns(model, signals);

    let rawWeights: Float64Array;
    switch (config.strategy) {
      case "risk-parity":
      case "equal-risk-contribution":
        rawWeights = computeRiskParityWeights(cov, N);
        break;
      case "minimum-variance":
        rawWeights = computeGlobalMinVarianceWeights(cov, N);
        break;
      case "maximum-diversification":
        rawWeights = this.solveMaxDiversification(cov, N, w0, config.constraints, assetNames);
        break;
      default:
        rawWeights = this.solveFactorTilt(
          model,
          cov,
          mu,
          config,
          w0,
          assetNames,
        );
        break;
    }

    const projected = this.projectConstraints(
      rawWeights,
      w0,
      config.constraints,
      assetNames,
    );

    const riskDecomp = decomposePortfolioRisk(projected, model);
    let expectedReturn = 0;
    for (let i = 0; i < N; i++) {
      expectedReturn += projected[i]! * (mu[i] ?? 0);
    }

    const { cost: implementationCost, turnover } = computeTransactionCost(
      projected,
      w0,
      config.transactionCosts,
    );

    const sharpeRatio =
      riskDecomp.totalRisk > 1e-12
        ? expectedReturn / riskDecomp.totalRisk
        : 0;

    return {
      weights: projected as unknown as Weights,
      factorExposures: riskDecomp.factorExposures,
      riskDecomposition: {
        systematicRisk: riskDecomp.systematicRisk,
        idiosyncraticRisk: riskDecomp.idiosyncraticRisk,
        totalRisk: riskDecomp.totalRisk,
        factorContributions: riskDecomp.factorContributions,
      },
      expectedReturn,
      expectedRisk: riskDecomp.totalRisk,
      sharpeRatio,
      implementationCost,
      turnover,
    };
  }

  /**
   * Projected gradient descent for factor-tilt / multi-factor optimization:
   * min_w  0.5 * ||B^T w - target||^2 + 0.5 * lambda * w^T Sigma w - mu^T w + tc * ||w - w0||^2
   */
  private solveFactorTilt(
    model: FactorModel,
    cov: CovarianceMatrix,
    mu: ArrayLike<number>,
    config: RiskPremiaConfig,
    w0: Float64Array,
    assetNames?: string[],
  ): Float64Array {
    const N = model.numAssets;
    const K = model.numFactors;
    const target = config.targetExposures;
    const hasTarget = target.length > 0 && K > 0;
    const lambda = Math.max(1e-4, config.riskAversion);
    const tcPenalty = (config.transactionCosts.linearCostBps ?? 10) / 10_000;

    let w: Float64Array<ArrayBufferLike> = new Float64Array(w0);
    const stepSize = 0.05;
    const maxIters = 150;

    for (let iter = 0; iter < maxIters; iter++) {
      const grad = new Float64Array(N);
      const exposures = hasTarget ? computeFactorExposures(w, model) : [];

      for (let i = 0; i < N; i++) {
        // Risk gradient: lambda * (Sigma * w)_i
        let covW = 0;
        for (let j = 0; j < N; j++) {
          covW += (cov[i * N + j] ?? 0) * w[j]!;
        }
        let g = lambda * covW - (mu[i] ?? 0);

        // Factor tracking error gradient: B * (B^T w - target)
        if (hasTarget) {
          let trackingGrad = 0;
          for (let k = 0; k < Math.min(K, target.length); k++) {
            const diff = (exposures[k] ?? 0) - (target[k] ?? 0);
            trackingGrad += getLoading(model, i, k) * diff;
          }
          g += 2.0 * trackingGrad;
        }

        // Smooth turnover regularization
        g += tcPenalty * (w[i]! - w0[i]!);
        grad[i] = g;
      }

      const next = new Float64Array(N);
      for (let i = 0; i < N; i++) {
        next[i] = w[i]! - stepSize * grad[i]!;
      }
      w = this.projectConstraints(next, w0, config.constraints, assetNames);
    }

    return w;
  }

  private solveMaxDiversification(
    cov: CovarianceMatrix,
    N: number,
    w0: Float64Array,
    constraints?: RiskPremiaConstraints,
    assetNames?: string[],
  ): Float64Array {
    const vols = new Float64Array(N);
    for (let i = 0; i < N; i++) {
      vols[i] = Math.sqrt(Math.max(1e-12, cov[i * N + i] ?? 1e-12));
    }

    let w: Float64Array<ArrayBufferLike> = new Float64Array(w0);
    const step = 0.05;
    for (let iter = 0; iter < 120; iter++) {
      let portVar = 0;
      let weightedVol = 0;
      const sigmaW = new Float64Array(N);
      for (let i = 0; i < N; i++) {
        weightedVol += w[i]! * vols[i]!;
        let sw = 0;
        for (let j = 0; j < N; j++) sw += (cov[i * N + j] ?? 0) * w[j]!;
        sigmaW[i] = sw;
        portVar += w[i]! * sw;
      }
      const portVol = Math.sqrt(Math.max(1e-12, portVar));
      const next = new Float64Array(N);
      for (let i = 0; i < N; i++) {
        // Gradient of (w^T sigma / portVol)
        const g =
          (vols[i]! * portVol - weightedVol * (sigmaW[i]! / portVol)) /
          (portVol * portVol);
        next[i] = w[i]! + step * g;
      }
      w = this.projectConstraints(next, w0, constraints, assetNames);
    }
    return w;
  }

  /**
   * Project weights onto box, ESG exclusion, turnover, and simplex constraints.
   */
  private projectConstraints(
    weights: Float64Array,
    prevWeights: Float64Array,
    constraints?: RiskPremiaConstraints,
    assetNames?: string[],
  ): Float64Array {
    const N = weights.length;
    const out = new Float64Array(weights);
    const longOnly = constraints?.longOnly ?? true;
    const minW = longOnly ? Math.max(0, constraints?.minWeight ?? 0) : (constraints?.minWeight ?? -1);
    const maxW = constraints?.maxWeight ?? 1;
    const excluded = new Set(constraints?.esgConstraints?.excludedAssets ?? []);

    for (let i = 0; i < N; i++) {
      if (assetNames && excluded.has(assetNames[i] ?? "")) {
        out[i] = 0;
      } else {
        out[i] = Math.min(maxW, Math.max(minW, out[i]!));
      }
    }

    // Normalize to sum to 1 (simplex projection)
    let sum = 0;
    for (let i = 0; i < N; i++) sum += out[i]!;
    if (Math.abs(sum) > 1e-12) {
      for (let i = 0; i < N; i++) out[i] = out[i]! / sum;
    } else {
      // Fallback to equal weight on non-excluded assets
      let eligible = 0;
      for (let i = 0; i < N; i++) {
        if (!assetNames || !excluded.has(assetNames[i] ?? "")) eligible++;
      }
      const eq = eligible > 0 ? 1 / eligible : 0;
      for (let i = 0; i < N; i++) {
        out[i] = assetNames && excluded.has(assetNames[i] ?? "") ? 0 : eq;
      }
    }

    // Re-clamp maxW iteratively if normalization pushed any asset above maxW
    for (let pass = 0; pass < 5; pass++) {
      let excess = 0;
      let freeSum = 0;
      for (let i = 0; i < N; i++) {
        if (out[i]! > maxW) {
          excess += out[i]! - maxW;
          out[i] = maxW;
        } else if (!assetNames || !excluded.has(assetNames[i] ?? "")) {
          freeSum += out[i]!;
        }
      }
      if (excess <= 1e-10 || freeSum <= 1e-10) break;
      for (let i = 0; i < N; i++) {
        if (out[i]! < maxW && (!assetNames || !excluded.has(assetNames[i] ?? ""))) {
          out[i] = out[i]! + excess * (out[i]! / freeSum);
        }
      }
    }

    // Enforce maxTurnover if specified (preserving hard ESG exclusions)
    if (constraints?.maxTurnover !== undefined && constraints.maxTurnover > 0) {
      let turnover = 0;
      for (let i = 0; i < N; i++) {
        turnover += Math.abs(out[i]! - prevWeights[i]!);
      }
      turnover *= 0.5;
      if (turnover > constraints.maxTurnover && turnover > 1e-12) {
        const scale = constraints.maxTurnover / turnover;
        for (let i = 0; i < N; i++) {
          if (assetNames && excluded.has(assetNames[i] ?? "")) {
            out[i] = 0;
          } else {
            out[i] = prevWeights[i]! + scale * (out[i]! - prevWeights[i]!);
          }
        }
        // Re-normalize non-excluded weights to sum to 1
        let adjSum = 0;
        for (let i = 0; i < N; i++) adjSum += out[i]!;
        if (adjSum > 1e-12) {
          for (let i = 0; i < N; i++) out[i] = out[i]! / adjSum;
        }
      }
    }

    return out;
  }
}
