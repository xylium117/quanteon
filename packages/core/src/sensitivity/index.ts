/**
 * Sensitivity Analysis Engine - Main Entry Point
 *
 * Provides a unified interface for all sensitivity analysis methods:
 * - One-At-A-Time (OAT) local sensitivity
 * - Tornado chart data generation
 * - Correlation analysis (Pearson, Spearman, Kendall, Partial)
 * - Sobol variance-based global sensitivity (Saltelli estimator)
 */

export * from './oat';
export * from './tornado';
export * from './correlation';
export * from './sobol';

import type {
  ExperimentModel,
  RandomVariable,
} from '../types';
import { getDistribution } from '../distributions';
import { createRNG } from '../random';
import { BUILTIN_FUNCTIONS, evaluateNode, solveExpressionOrder } from '../expression/parser';
import {
  oneAtATime,
  perturbParameter,
  type OATResult,
  type ParamRanges,
  type ModelFunction
} from './oat';
import { calculateTornadoData, type TornadoPoint, type TornadoChartData } from './tornado';
import {
  pearsonCorrelation,
  spearmanCorrelation,
  correlationMatrix,
  spearmanCorrelationMatrix,
  kendallTau,
  partialCorrelation
} from './correlation';
import {
  sobolIndices,
  sobolAnalysis,
  type ParamDistribution,
  type SobolResult,
  type SobolAnalysisResult,
  type SobolConfig
} from './sobol';

/**
 * Configuration for sensitivity analysis
 */
export interface SensitivityConfig {
  /** Number of iterations for Monte Carlo simulations */
  nSamples?: number;
  /** Perturbation factor for OAT (default: 0.2) */
  perturbationFactor?: number;
  /** Random seed for reproducibility */
  seed?: number;
  /** Target output variable symbol */
  targetOutputSymbol?: string;
  /** Confidence level for simulations */
  confidenceLevel?: number;
}

/**
 * Result of a full sensitivity analysis
 */
export interface SensitivityAnalysisResult {
  /** OAT results for each parameter */
  oatResults: OATResult[];
  /** Tornado chart data */
  tornadoData: TornadoChartData;
  /** Pearson correlation matrix */
  pearsonMatrix: number[][];
  /** Spearman correlation matrix */
  spearmanMatrix: number[][];
  /** Parameter names in correlation matrices */
  parameterNames: string[];
  /** Sobol indices (first-order and total-order) */
  sobolIndices: SobolResult[];
  /** Total output variance from Sobol analysis */
  totalVariance: number;
}

/**
 * Main Sensitivity Analyzer Class
 *
 * Provides a high-level interface for running comprehensive sensitivity
 * analysis on simulation models.
 */
export class SensitivityAnalyzer {
  private config: Required<SensitivityConfig>;

  constructor(config: SensitivityConfig = {}) {
    this.config = {
      nSamples: config.nSamples ?? 1000,
      perturbationFactor: config.perturbationFactor ?? 0.2,
      seed: config.seed ?? 42,
      targetOutputSymbol: config.targetOutputSymbol ?? '',
      confidenceLevel: config.confidenceLevel ?? 0.95,
    };
  }

  /**
   * Compile a fast deterministic evaluator for an ExperimentModel's expressions.
   */
  private compileModelEvaluator(
    model: ExperimentModel,
    targetSymbol: string
  ): (values: Record<string, number>) => number {
    const { ordered } = solveExpressionOrder(model.expressions);
    const outputExpr =
      model.outputVariables.find((o) => o.symbol === targetSymbol) ??
      model.outputVariables[0];
    const resolvedTarget =
      targetSymbol ||
      outputExpr?.symbol ||
      ordered[ordered.length - 1]?.symbol ||
      '';

    return (values: Record<string, number>): number => {
      const ctx: Record<string, number> = { ...values };
      const evalCtx = {
        variables: ctx,
        functions: BUILTIN_FUNCTIONS,
        randomVariables: {},
      };
      for (const item of ordered) {
        const val = evaluateNode(item.ast, evalCtx);
        ctx[item.symbol] = Number.isFinite(val) ? val : 0;
      }
      const out = ctx[resolvedTarget];
      return typeof out === 'number' && Number.isFinite(out) ? out : 0;
    };
  }

  /**
   * Compute analytical mean and standard deviation for a RandomVariable.
   */
  private getVariableStats(v: RandomVariable): { mean: number; std: number } {
    try {
      const dist = getDistribution(v.distribution);
      const mean = dist.mean(v.parameters);
      const variance = dist.variance(v.parameters);
      return {
        mean: Number.isFinite(mean) ? mean : (v.parameters['mean'] ?? v.parameters['mu'] ?? 0),
        std:
          Number.isFinite(variance) && variance > 0
            ? Math.sqrt(variance)
            : Math.max(Math.abs(mean) * 0.1, 1),
      };
    } catch {
      const mean = v.parameters['mean'] ?? v.parameters['mu'] ?? 0;
      const std = Math.sqrt(
        v.parameters['variance'] ??
          (v.parameters['sigma'] !== undefined ? v.parameters['sigma'] ** 2 : 1)
      );
      return { mean, std };
    }
  }

  /**
   * Runs One-At-A-Time sensitivity analysis on an ExperimentModel using
   * Common Random Numbers (CRN) Monte Carlo expectation so both smooth
   * and non-smooth / indicator models (e.g. step(), max(), Pi estimation)
   * produce accurate expected output deltas.
   */
  async runOAT(model: ExperimentModel): Promise<OATResult[]> {
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';
    const evaluate = this.compileModelEvaluator(model, targetSymbol);
    const factor = Math.max(0.01, this.config.perturbationFactor);
    const nSamples = Math.max(400, Math.min(this.config.nSamples, 1500));
    const rng = createRNG(this.config.seed);

    const fixedParams: Record<string, number> = {};
    const baseParams: Record<string, number> = {};
    const paramMeta: { symbol: string; delta: number }[] = [];

    for (const p of model.parameters) {
      fixedParams[p.symbol] = p.value;
      baseParams[p.symbol] = p.value;
      const delta = p.value !== 0 ? Math.abs(p.value) * factor : factor;
      paramMeta.push({ symbol: p.symbol, delta });
    }

    const distSamplers = model.variables.map((v) => {
      const { mean, std } = this.getVariableStats(v);
      baseParams[v.symbol] = mean;
      const delta = mean !== 0 ? Math.abs(mean) * factor : std * factor;
      paramMeta.push({ symbol: v.symbol, delta });
      return {
        symbol: v.symbol,
        dist: getDistribution(v.distribution),
        params: v.parameters,
      };
    });

    // Generate shared CRN sample realizations once
    const realizations: Record<string, number>[] = new Array(nSamples);
    let baseSum = 0;
    for (let i = 0; i < nSamples; i++) {
      const sample: Record<string, number> = { ...fixedParams };
      for (const s of distSamplers) {
        const draw = s.dist.sample(s.params, rng);
        sample[s.symbol] = Number.isFinite(draw) ? draw : 0;
      }
      realizations[i] = sample;
      baseSum += evaluate(sample);
    }
    const baseOutput = baseSum / nSamples;

    const results: OATResult[] = [];

    for (const { symbol, delta } of paramMeta) {
      const baseValue = baseParams[symbol] ?? 0;
      const lowValue = baseValue - delta;
      const highValue = baseValue + delta;

      let lowSum = 0;
      let highSum = 0;
      for (let i = 0; i < nSamples; i++) {
        const sample = realizations[i]!;
        const orig = sample[symbol] ?? 0;
        sample[symbol] = orig - delta;
        lowSum += evaluate(sample);
        sample[symbol] = orig + delta;
        highSum += evaluate(sample);
        sample[symbol] = orig;
      }

      const lowOutput = lowSum / nSamples;
      const highOutput = highSum / nSamples;
      const swing = Math.abs(highOutput - lowOutput);

      results.push({
        parameter: symbol,
        baseValue,
        lowValue,
        highValue,
        lowOutput,
        highOutput,
        baseOutput,
        swing,
      });
    }

    return results.sort((a, b) => b.swing - a.swing);
  }

  /**
   * Runs full sensitivity analysis including OAT, Tornado, Correlation, and Sobol
   */
  async analyze(model: ExperimentModel): Promise<SensitivityAnalysisResult> {
    const oatResults = await this.runOAT(model);
    const tornadoData = calculateTornadoData(oatResults);

    const allParams = [...model.parameters, ...model.variables];
    const parameterNames = allParams.map((p) => p.symbol);
    const nCorrSamples = Math.max(200, Math.min(this.config.nSamples, 2000));

    const { pearsonMatrix, spearmanMatrix } = await this.computeCorrelationMatrices(
      model,
      parameterNames,
      nCorrSamples
    );

    const sobolResult = await this.runSobol(model);

    return {
      oatResults,
      tornadoData,
      pearsonMatrix,
      spearmanMatrix,
      parameterNames,
      sobolIndices: sobolResult.parameters,
      totalVariance: sobolResult.totalVariance,
    };
  }

  /**
   * Computes correlation matrices from real joint Monte Carlo samples
   */
  private async computeCorrelationMatrices(
    model: ExperimentModel,
    parameterNames: string[],
    nSamples: number
  ): Promise<{ pearsonMatrix: number[][]; spearmanMatrix: number[][] }> {
    const k = parameterNames.length;
    const samples: number[][] = Array.from({ length: k }, () => new Array(nSamples).fill(0));
    const outputs: number[] = new Array(nSamples).fill(0);

    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';
    const evaluate = this.compileModelEvaluator(model, targetSymbol);
    const rng = createRNG(this.config.seed);

    const fixedParams: Record<string, number> = {};
    for (const p of model.parameters) {
      fixedParams[p.symbol] = p.value;
    }

    const distSamplers = model.variables.map((v) => ({
      symbol: v.symbol,
      dist: getDistribution(v.distribution),
      params: v.parameters,
    }));

    for (let i = 0; i < nSamples; i++) {
      const sampleValues: Record<string, number> = { ...fixedParams };
      for (const s of distSamplers) {
        const draw = s.dist.sample(s.params, rng);
        sampleValues[s.symbol] = Number.isFinite(draw) ? draw : 0;
      }

      outputs[i] = evaluate(sampleValues);

      for (let j = 0; j < k; j++) {
        samples[j]![i] = sampleValues[parameterNames[j]!] ?? 0;
      }
    }

    // Add output as last variable for correlation
    samples.push(outputs);

    const pearsonMatrix = correlationMatrix(samples);
    const spearmanMatrix = spearmanCorrelationMatrix(samples);

    return { pearsonMatrix, spearmanMatrix };
  }

  /**
   * Runs Sobol global sensitivity analysis
   */
  private async runSobol(model: ExperimentModel): Promise<SobolAnalysisResult> {
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';
    const evaluate = this.compileModelEvaluator(model, targetSymbol);
    const allParams = [...model.parameters, ...model.variables];

    const paramDistributions: ParamDistribution[] = allParams.map((p) => ({
      name: p.symbol,
      sample: (u: number) => {
        const cu = Math.max(1e-6, Math.min(1 - 1e-6, u));
        if ('value' in p) {
          const range = Math.abs(p.value) * this.config.perturbationFactor || 0.2;
          return p.value + (cu - 0.5) * 2 * range;
        }
        const { mean, std } = this.getVariableStats(p);
        const min = p.parameters['min'];
        const max = p.parameters['max'];
        if (typeof min === 'number' && typeof max === 'number' && max > min) {
          return min + cu * (max - min);
        }
        return mean + (cu - 0.5) * 3.4641 * std;
      },
    }));

    return sobolAnalysis(paramDistributions, evaluate, {
      nSamples: Math.min(this.config.nSamples, 256),
      seed: this.config.seed,
    });
  }

  /**
   * Static method for quick OAT analysis without full class instantiation
   */
  static async quickOAT(
    model: ExperimentModel,
    targetOutputSymbol: string,
    nSamples: number = 2000
  ): Promise<OATResult[]> {
    const analyzer = new SensitivityAnalyzer({
      targetOutputSymbol,
      nSamples
    });
    return analyzer.runOAT(model);
  }

  /**
   * Static method for quick Sobol analysis
   */
  static async quickSobol(
    paramDistributions: ParamDistribution[],
    evaluate: (values: Record<string, number>) => number,
    nSamples: number = 500
  ): Promise<SobolResult[]> {
    return sobolIndices(paramDistributions, evaluate, { nSamples });
  }
}

/**
 * Run sensitivity analysis on an ExperimentModel and return per-parameter SensitivityResult[].
 */
export async function runSensitivityAnalysis(
  model: ExperimentModel,
  targetOutputSymbol?: string,
  perturbationFactor: number = 0.2
): Promise<import('../types').SensitivityResult[]> {
  const analyzer = new SensitivityAnalyzer({
    targetOutputSymbol: targetOutputSymbol || '',
    perturbationFactor,
  });
  const analysis = await analyzer.analyze(model);
  const outputIdx = analysis.parameterNames.length;

  const nameLookup = new Map<string, string>();
  for (const v of model.variables) nameLookup.set(v.symbol, v.name);
  for (const p of model.parameters) nameLookup.set(p.symbol, p.name);

  const tornadoPoints: import('../types').TornadoPoint[] = analysis.oatResults.map((r) => ({
    parameter: r.parameter,
    lowValue: r.lowOutput,
    highValue: r.highOutput,
    baseValue: r.baseOutput,
    impact: r.swing,
  }));

  const rawRows = analysis.oatResults.map((r) => {
    const paramIdx = analysis.parameterNames.indexOf(r.parameter);
    const rawPearson =
      paramIdx >= 0 ? (analysis.pearsonMatrix[paramIdx]?.[outputIdx] ?? 0) : 0;
    const rawSpearman =
      paramIdx >= 0 ? (analysis.spearmanMatrix[paramIdx]?.[outputIdx] ?? 0) : 0;
    const pearson = Number.isFinite(rawPearson) ? rawPearson : 0;
    const spearman = Number.isFinite(rawSpearman) ? rawSpearman : 0;
    const sobol = analysis.sobolIndices.find((s) => s.parameter === r.parameter);
    return { r, pearson, spearman, sobol };
  });

  const totalR2 = rawRows.reduce((sum, row) => sum + row.pearson * row.pearson, 0);
  const totalSwing2 = rawRows.reduce((sum, row) => sum + row.r.swing * row.r.swing, 0);

  return rawRows.map(({ r, pearson, spearman, sobol }) => {
    const varianceShare =
      totalR2 > 1e-12
        ? (pearson * pearson) / totalR2
        : totalSwing2 > 1e-12
          ? (r.swing * r.swing) / totalSwing2
          : 0;
    const point = tornadoPoints.find((t) => t.parameter === r.parameter);
    return {
      variableId: r.parameter,
      variableName: nameLookup.get(r.parameter) ?? r.parameter,
      correlation: pearson,
      rankCorrelation: spearman,
      varianceContribution: varianceShare,
      sobolIndex: sobol?.firstOrder,
      tornadoData: point ? [point] : tornadoPoints,
    };
  });
}

/**
 * Convenience functions for direct use
 */
export {
  oneAtATime,
  perturbParameter,
  calculateTornadoData,
  pearsonCorrelation,
  spearmanCorrelation,
  correlationMatrix,
  spearmanCorrelationMatrix,
  kendallTau,
  partialCorrelation,
  sobolIndices,
  sobolAnalysis,
};

export type {
  OATResult,
  ParamRanges,
  ModelFunction,
  TornadoPoint,
  TornadoChartData,
  ParamDistribution,
  SobolResult,
  SobolAnalysisResult,
  SobolConfig,
};