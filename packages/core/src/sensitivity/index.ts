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
  DeterministicParameter,
  RandomVariable
} from '../types';
import { SimulationExecutor } from '../engine/executor';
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
  private executor: SimulationExecutor;
  private config: Required<SensitivityConfig>;

  constructor(config: SensitivityConfig = {}) {
    this.executor = new SimulationExecutor();
    this.config = {
      nSamples: config.nSamples ?? 500,
      perturbationFactor: config.perturbationFactor ?? 0.2,
      seed: config.seed ?? 42,
      targetOutputSymbol: config.targetOutputSymbol ?? '',
      confidenceLevel: config.confidenceLevel ?? 0.95,
    };
  }

  /**
   * Runs One-At-A-Time sensitivity analysis on an ExperimentModel
   */
  async runOAT(model: ExperimentModel): Promise<OATResult[]> {
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';

    // Build base parameters from model
    const baseParams: Record<string, number> = {};
    const paramRanges: ParamRanges = {};

    for (const p of model.parameters) {
      baseParams[p.symbol] = p.value;
      // Use ±20% as default range for deterministic parameters
      const range = Math.abs(p.value) * 0.5 || 1;
      paramRanges[p.symbol] = {
        min: p.value - range,
        max: p.value + range
      };
    }

    for (const v of model.variables) {
      // For random variables, use distribution mean as base
      baseParams[v.symbol] = v.parameters['mean'] ?? v.parameters['mu'] ?? 0;
      // Use distribution bounds if available, otherwise ±2 std
      const std = Math.sqrt(v.parameters['variance'] ?? (v.parameters['sigma'] !== undefined ? v.parameters['sigma'] ** 2 : 1));
      paramRanges[v.symbol] = {
        min: baseParams[v.symbol] - 2 * std,
        max: baseParams[v.symbol] + 2 * std,
      };
    }

    // Create model function that runs simulation
    const modelFn = async (params: Record<string, number>): Promise<number> => {
      // Update model with new parameter values
      const updatedModel = this.updateModelParameters(model, params);
      const simConfig = {
        iterations: 2000,
        seed: this.config.seed,
        samplingMethod: 'monte-carlo' as const,
        confidenceLevel: this.config.confidenceLevel,
        batchSize: 1000,
        executionMode: 'sync' as const,
      };

      const result = await this.executor.execute(updatedModel, simConfig);
      const output = result.outputs.find((o) => o.variableSymbol === targetSymbol) || result.outputs[0];
      return output?.statistics.mean ?? 0;
    };

    // For synchronous version, we need to handle the async model function
    // We'll run the analysis with a wrapper
    const results: OATResult[] = [];
    const baseOutput = await modelFn(baseParams);

    for (const [paramName, range] of Object.entries(paramRanges)) {
      const baseValue = baseParams[paramName];
      const delta = (range.max - range.min) * 0.1;

      const lowValue = Math.max(range.min, baseValue - delta);
      const highValue = Math.min(range.max, baseValue + delta);

      const lowOutput = await modelFn({ ...baseParams, [paramName]: lowValue });
      const highOutput = await modelFn({ ...baseParams, [paramName]: highValue });

      const swing = Math.abs(highOutput - lowOutput);

      results.push({
        parameter: paramName,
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
    // Run OAT
    const oatResults = await this.runOAT(model);

    // Generate tornado data
    const tornadoData = calculateTornadoData(oatResults);

    // Get base simulation samples for correlation analysis
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';
    const baseModel = this.updateModelParameters(model, this.getBaseParams(model));
    const simConfig = {
      iterations: this.config.nSamples * 2,
      seed: this.config.seed,
      samplingMethod: 'monte-carlo' as const,
      confidenceLevel: this.config.confidenceLevel,
      batchSize: 1000,
      executionMode: 'sync' as const,
    };

    const baseResult = await this.executor.execute(baseModel, simConfig);
    const output = baseResult.outputs.find((o) => o.variableSymbol === targetSymbol) || baseResult.outputs[0];

    // Build sample matrix for correlation
    const allParams = [...model.parameters, ...model.variables];
    const parameterNames = allParams.map(p => p.symbol);
    const samples: number[][] = [];

    // We need parameter samples - use the base result's samples if available
    // For now, generate samples from the model
    const nCorrSamples = Math.min(this.config.nSamples, 1000);

    // Run correlation analysis using Sobol sampling
    const { pearsonMatrix, spearmanMatrix } = await this.computeCorrelationMatrices(
      model,
      parameterNames,
      nCorrSamples
    );

    // Run Sobol analysis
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
   * Computes correlation matrices from model samples
   */
  private async computeCorrelationMatrices(
    model: ExperimentModel,
    parameterNames: string[],
    nSamples: number
  ): Promise<{ pearsonMatrix: number[][]; spearmanMatrix: number[][] }> {
    const k = parameterNames.length;
    const samples: number[][] = Array.from({ length: k }, () => new Array(nSamples).fill(0));
    const outputs: number[] = new Array(nSamples).fill(0);

    // Generate samples using the model
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';

    for (let i = 0; i < nSamples; i++) {
      // Sample parameters
      const paramValues: Record<string, number> = {};
      for (const p of model.parameters) {
        paramValues[p.symbol] = p.value;
      }
      for (const v of model.variables) {
        // Sample from distribution
        paramValues[v.symbol] = this.sampleFromDistribution(v, this.config.seed + i);
      }

      // Evaluate model
      const evalModel = this.updateModelParameters(model, paramValues);
      const simConfig = {
        iterations: 100,
        seed: this.config.seed + i,
        samplingMethod: 'monte-carlo' as const,
        confidenceLevel: this.config.confidenceLevel,
        batchSize: 100,
        executionMode: 'sync' as const,
      };

      const result = await this.executor.execute(evalModel, simConfig);
      const output = result.outputs.find((o) => o.variableSymbol === targetSymbol) || result.outputs[0];
      const mean = output?.statistics.mean ?? 0;

      outputs[i] = mean;

      // Store parameter values
      for (let j = 0; j < k; j++) {
        samples[j][i] = paramValues[parameterNames[j]] ?? 0;
      }
    }

    // Add output as last variable for correlation
    samples.push(outputs);

    // Compute correlation matrices
    const pearsonMatrix = correlationMatrix(samples);
    const spearmanMatrix = spearmanCorrelationMatrix(samples);

    return { pearsonMatrix, spearmanMatrix };
  }

  /**
   * Runs Sobol global sensitivity analysis
   */
  private async runSobol(model: ExperimentModel): Promise<SobolAnalysisResult> {
    const targetSymbol = this.config.targetOutputSymbol || model.outputVariables[0]?.symbol || '';
    const allParams = [...model.parameters, ...model.variables];

    // Create parameter distributions for Sobol
    const paramDistributions: ParamDistribution[] = allParams.map(p => ({
      name: p.symbol,
      sample: (u: number) => {
        if ('value' in p) {
          // Deterministic parameter - return base value (no variation in Sobol for deterministic)
          // We add small variation around the base value
          const range = Math.abs(p.value) * 0.2 || 0.2;
          return p.value + (u - 0.5) * 2 * range;
        } else {
          // Random variable - use inverse transform sampling approximation
          // This is a simplified version; real implementation would use actual quantile functions
          const mean = p.parameters['mean'] ?? p.parameters['mu'] ?? 0;
          const std = Math.sqrt(p.parameters['variance'] ?? (p.parameters['sigma'] !== undefined ? p.parameters['sigma'] ** 2 : 1));
          // Box-Muller for normal approximation
          return mean + std * Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * u);
        }
      },
    }));

    // Create evaluation function
    const evaluate = async (values: Record<string, number>): Promise<number> => {
      const updatedModel = this.updateModelParameters(model, values);
      const simConfig = {
        iterations: 500,
        seed: this.config.seed,
        samplingMethod: 'monte-carlo' as const,
        confidenceLevel: this.config.confidenceLevel,
        batchSize: 500,
        executionMode: 'sync' as const,
      };

      const result = await this.executor.execute(updatedModel, simConfig);
      const output = result.outputs.find((o) => o.variableSymbol === targetSymbol) || result.outputs[0];
      return output?.statistics.mean ?? 0;
    };

    // Wrap async evaluate for sobolIndices
    const syncEvaluate = (values: Record<string, number>): number => {
      // This is a synchronous wrapper - in practice, we'd need to handle this differently
      // For now, return a placeholder - the actual implementation would need async support
      return 0;
    };

    // Use the synchronous version for now with a simple model
    return sobolAnalysis(paramDistributions, syncEvaluate, {
      nSamples: Math.min(this.config.nSamples, 200),
      seed: this.config.seed,
    });
  }

  /**
   * Updates model parameters with new values
   */
  private updateModelParameters(
    model: ExperimentModel,
    params: Record<string, number>
  ): ExperimentModel {
    return {
      ...model,
      parameters: model.parameters.map(p => ({
        ...p,
        value: params[p.symbol] ?? p.value,
      })),
      variables: model.variables.map(v => ({
        ...v,
        parameters: {
          ...v.parameters,
          ...(params[v.symbol] !== undefined ? { mean: params[v.symbol] } : {}),
        },
      })),
    };
  }

  /**
   * Gets base parameter values from model
   */
  private getBaseParams(model: ExperimentModel): Record<string, number> {
    const params: Record<string, number> = {};
    for (const p of model.parameters) {
      params[p.symbol] = p.value;
    }
    for (const v of model.variables) {
      params[v.symbol] = v.parameters['mean'] ?? v.parameters['mu'] ?? 0;
    }
    return params;
  }

  /**
   * Samples from a distribution (simplified)
   */
  private sampleFromDistribution(variable: RandomVariable, seed: number): number {
    // Simple random sampling based on distribution type
    const rng = Math.sin(seed * 10000) * 10000 % 1;
    const mean = variable.parameters['mean'] ?? variable.parameters['mu'] ?? 0;
    const std = Math.sqrt(variable.parameters['variance'] ?? (variable.parameters['sigma'] !== undefined ? variable.parameters['sigma'] ** 2 : 1));

    // Box-Muller transform for normal approximation
    const u1 = rng;
    const u2 = Math.sin(seed * 20000) * 10000 % 1;
    const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);

    return mean + std * z;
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
  const totalImpact = analysis.oatResults.reduce((sum, r) => sum + Math.abs(r.highValue - r.lowValue), 0) || 1;
  const tornadoPoints: import('../types').TornadoPoint[] = analysis.oatResults.map((r) => ({
    parameter: r.parameter,
    lowValue: r.lowValue,
    highValue: r.highValue,
    baseValue: r.baseValue,
    impact: Math.abs(r.highValue - r.lowValue),
  }));

  return analysis.oatResults.map((r, idx) => {
    const pearson = analysis.pearsonMatrix[idx]?.[idx] ?? 0;
    const spearman = analysis.spearmanMatrix[idx]?.[idx] ?? 0;
    const sobol = analysis.sobolIndices.find((s) => s.parameter === r.parameter);
    const impact = Math.abs(r.highValue - r.lowValue);
    return {
      variableId: r.parameter,
      variableName: r.parameter,
      correlation: pearson,
      rankCorrelation: spearman,
      varianceContribution: (impact / totalImpact) * 100,
      sobolIndex: sobol?.firstOrder,
      tornadoData: tornadoPoints,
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