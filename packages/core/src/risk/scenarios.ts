/**
 * Scenario Analysis Engine
 *
 * Provides framework for running what-if scenarios and stress tests
 * on simulation models with configurable parameter overrides.
 */

import type {
  SimulationConfig,
  SimulationResults,
  ScenarioResult,
  RiskMetrics,
} from "../types";
import { RiskAnalyzer } from "./index";

/**
 * Configuration for a single scenario
 */
export interface ScenarioConfig {
  /** Unique name for the scenario */
  name: string;
  /** Description of the scenario */
  description?: string;
  /** Parameter overrides for this scenario */
  parameterOverrides: Record<string, number>;
  /** Variable distribution overrides */
  variableOverrides?: Record<
    string,
    {
      distribution?: string;
      parameters?: Record<string, number>;
    }
  >;
  /** Simulation config overrides */
  simulationConfig?: Partial<SimulationConfig>;
  /** Tags for grouping/filtering */
  tags?: string[];
}

/**
 * Result of running a single scenario
 */
export interface ScenarioOutput {
  /** Scenario configuration that was run */
  config: ScenarioConfig;
  /** Simulation results */
  results: SimulationResults;
  /** Risk metrics computed from results */
  riskMetrics: RiskMetrics;
  /** Execution time in milliseconds */
  executionTimeMs: number;
  /** Any errors that occurred */
  error?: string;
}

/**
 * Comparison metrics across scenarios
 */
export interface ScenarioComparisonMetrics {
  /** Scenario names in order */
  scenarioNames: string[];
  /** Risk metric comparisons */
  riskComparison: Record<string, number[]>;
  /** Output variable statistics comparison */
  outputComparison: Record<
    string,
    {
      mean: number[];
      std: number[];
      min: number[];
      max: number[];
      var95: number[];
      cvar95: number[];
    }
  >;
  /** Rank correlation of outputs across scenarios */
  rankCorrelations: number[][];
  /** Worst-case scenario for each metric */
  worstCase: Record<string, { scenario: string; value: number }>;
  /** Best-case scenario for each metric */
  bestCase: Record<string, { scenario: string; value: number }>;
}

type ComparisonMetrics = ScenarioComparisonMetrics;

/**
 * Base model interface for scenario engine
 */
export interface BaseModel {
  /** Model identifier */
  id: string;
  /** Model name */
  name: string;
  /** Run simulation with given config and return samples */
  simulate(
    config: SimulationConfig,
    parameterOverrides?: Record<string, number>,
  ): Promise<SimulationResults>;
  /** Get current parameter values */
  getParameters(): Record<string, number>;
  /** Get variable definitions */
  getVariables(): Array<{
    id: string;
    name: string;
    distribution: string;
    parameters: Record<string, number>;
  }>;
}

/**
 * ScenarioEngine class for running and comparing what-if scenarios
 */
export class ScenarioEngine {
  private baseModel: BaseModel;
  private riskAnalyzer: RiskAnalyzer;
  private scenarioCache: Map<string, ScenarioOutput> = new Map();

  constructor(baseModel: BaseModel) {
    this.baseModel = baseModel;
    this.riskAnalyzer = new RiskAnalyzer();
  }

  /**
   * Runs a single scenario with the given configuration
   */
  async runScenario(config: ScenarioConfig): Promise<ScenarioOutput> {
    const startTime = Date.now();

    try {
      // Merge simulation configs
      const simConfig: SimulationConfig = {
        ...this.getDefaultSimulationConfig(),
        ...config.simulationConfig,
      };

      // Run simulation with parameter overrides
      const results = await this.baseModel.simulate(
        simConfig,
        config.parameterOverrides,
      );

      // Calculate risk metrics
      const outputSamples = results.outputs[0]?.samples ?? [];
      const riskAnalysis = this.riskAnalyzer.analyze(
        outputSamples,
        simConfig.confidenceLevel,
      );

      const executionTimeMs = Date.now() - startTime;

      const output: ScenarioOutput = {
        config,
        results,
        riskMetrics: riskAnalysis.metrics,
        executionTimeMs,
      };

      // Cache result
      this.scenarioCache.set(config.name, output);

      return output;
    } catch (error) {
      return {
        config,
        results: {} as SimulationResults,
        riskMetrics: {} as RiskMetrics,
        executionTimeMs: Date.now() - startTime,
        error: error instanceof Error ? error.message : "Unknown error",
      };
    }
  }

  /**
   * Runs multiple scenarios in sequence (or parallel with concurrency control)
   */
  async runScenarios(
    scenarioConfigs: ScenarioConfig[],
    options: {
      concurrency?: number;
      onProgress?: (completed: number, total: number) => void;
    } = {},
  ): Promise<ScenarioOutput[]> {
    const concurrency = options.concurrency ?? 3;
    const results: ScenarioOutput[] = [];
    const queue = [...scenarioConfigs];

    const runNext = async (): Promise<void> => {
      if (queue.length === 0) return;

      const config = queue.shift()!;
      const result = await this.runScenario(config);
      results.push(result);

      options.onProgress?.(results.length, scenarioConfigs.length);

      if (queue.length > 0) {
        await runNext();
      }
    };

    // Run with controlled concurrency
    const workers = Array.from(
      { length: Math.min(concurrency, scenarioConfigs.length) },
      () => runNext(),
    );

    await Promise.all(workers);

    // Sort results by scenario name for consistent ordering
    return results.sort((a, b) => a.config.name.localeCompare(b.config.name));
  }

  /**
   * Compares multiple scenario results and computes comparison metrics
   */
  compareScenarios(results: ScenarioOutput[]): ComparisonMetrics {
    if (results.length === 0) {
      throw new Error("Cannot compare empty scenario results");
    }

    const scenarioNames = results.map((r) => r.config.name);

    // Risk metric comparison
    const riskComparison: Record<string, number[]> = {};
    const riskMetricNames = [
      "var",
      "cvar",
      "probabilityOfExceedance",
      "exceedanceThreshold",
    ] as const;

    for (const metric of riskMetricNames) {
      riskComparison[metric] = results.map((r) => r.riskMetrics[metric] ?? 0);
    }

    // Output variable comparison
    const outputComparison: ComparisonMetrics["outputComparison"] = {};

    // Assume all scenarios have same output structure
    const firstOutput = results[0].results.outputs;
    for (const outputVar of firstOutput) {
      const varId = outputVar.variableId;
      const values: number[][] = results.map((r) => {
        const out = r.results.outputs.find((o) => o.variableId === varId);
        return out?.samples ?? [];
      });

      outputComparison[varId] = {
        mean: values.map((v) =>
          v.length > 0 ? v.reduce((a, b) => a + b, 0) / v.length : 0,
        ),
        std: values.map((v) => this.calculateStd(v)),
        min: values.map((v) => (v.length > 0 ? Math.min(...v) : 0)),
        max: values.map((v) => (v.length > 0 ? Math.max(...v) : 0)),
        var95: values.map((v) => this.riskAnalyzer.calculateVaR(v, 0.95)),
        cvar95: values.map((v) => this.riskAnalyzer.calculateCVaR(v, 0.95)),
      };
    }

    // Rank correlations between scenarios (using first output variable)
    const firstVarId = firstOutput[0]?.variableId;
    if (firstVarId) {
      const valueArrays = results.map((r) => {
        const out = r.results.outputs.find((o) => o.variableId === firstVarId);
        return out?.samples ?? [];
      });
      const rankCorrelations = this.calculateRankCorrelationMatrix(valueArrays);
      return {
        scenarioNames,
        riskComparison,
        outputComparison,
        rankCorrelations,
        worstCase: this.findWorstCase(
          results,
          riskComparison,
          outputComparison,
        ),
        bestCase: this.findBestCase(results, riskComparison, outputComparison),
      };
    }

    return {
      scenarioNames,
      riskComparison,
      outputComparison,
      rankCorrelations: [],
      worstCase: {},
      bestCase: {},
    };
  }

  /**
   * Runs a stress test with a set of pre-defined extreme scenarios
   */
  async runStressTests(
    baseConfig: SimulationConfig,
    stressScenarios: Array<{
      name: string;
      shocks?: Record<string, number>;
      parameterOverrides?: Record<string, number>;
    }>,
  ): Promise<ScenarioOutput[]> {
    const scenarioConfigs: ScenarioConfig[] = stressScenarios.map((s) => ({
      name: s.name,
      description: `Stress test: ${s.name}`,
      parameterOverrides: s.shocks || s.parameterOverrides || {},
      simulationConfig: baseConfig,
      tags: ["stress-test"],
    }));

    return this.runScenarios(scenarioConfigs);
  }

  /**
   * Runs historical scenario analysis using historical market data
   */
  async runHistoricalScenarios(
    baseConfig: SimulationConfig,
    historicalPeriods: Array<{
      name: string;
      startDate: string;
      endDate: string;
      parameterValues: Record<string, number>;
    }>,
  ): Promise<ScenarioOutput[]> {
    const scenarioConfigs: ScenarioConfig[] = historicalPeriods.map((p) => ({
      name: p.name,
      description: `Historical period: ${p.startDate} to ${p.endDate}`,
      parameterOverrides: p.parameterValues,
      simulationConfig: baseConfig,
      tags: ["historical"],
    }));

    return this.runScenarios(scenarioConfigs);
  }

  /**
   * Generates a scenario report with key findings
   */
  generateReport(
    results: ScenarioOutput[],
    comparison: ComparisonMetrics,
  ): string {
    const lines: string[] = [
      "# Scenario Analysis Report",
      "",
      `Generated: ${new Date().toISOString()}`,
      `Scenarios Analyzed: ${results.length}`,
      "",
      "## Summary",
      "",
    ];

    // Risk metric summary table
    lines.push(
      "| Scenario | VaR (95%) | CVaR (95%) | Max Loss | P(Exceedance) |",
    );
    lines.push(
      "|----------|-----------|------------|----------|---------------|",
    );

    for (const result of results) {
      const { riskMetrics } = result;
      lines.push(
        `| ${result.config.name} | ${riskMetrics.var.toFixed(2)} | ${riskMetrics.cvar.toFixed(2)} | ${riskMetrics.tailRisk.maxLoss.toFixed(2)} | ${riskMetrics.probabilityOfExceedance.toFixed(4)} |`,
      );
    }

    lines.push("", "## Key Findings", "");

    // Worst-case analysis
    for (const [metric, worst] of Object.entries(comparison.worstCase)) {
      lines.push(
        `- **Worst ${metric}**: ${worst.scenario} (${worst.value.toFixed(2)})`,
      );
    }

    lines.push("");
    for (const [metric, best] of Object.entries(comparison.bestCase)) {
      lines.push(
        `- **Best ${metric}**: ${best.scenario} (${best.value.toFixed(2)})`,
      );
    }

    lines.push("", "## Scenario Details", "");

    for (const result of results) {
      lines.push(`### ${result.config.name}`);
      if (result.config.description) {
        lines.push(result.config.description);
      }
      lines.push("");
      lines.push(`- Execution time: ${result.executionTimeMs}ms`);
      lines.push(`- Iterations: ${result.results.iterationsCompleted}`);
      lines.push(`- VaR (95%): ${result.riskMetrics.var.toFixed(2)}`);
      lines.push(`- CVaR (95%): ${result.riskMetrics.cvar.toFixed(2)}`);
      if (result.error) {
        lines.push(`- **Error**: ${result.error}`);
      }
      lines.push("");
    }

    return lines.join("\n");
  }

  /**
   * Gets cached scenario result
   */
  getCachedScenario(name: string): ScenarioOutput | undefined {
    return this.scenarioCache.get(name);
  }

  /**
   * Clears the scenario cache
   */
  clearCache(): void {
    this.scenarioCache.clear();
  }

  // Private helper methods

  private getDefaultSimulationConfig(): SimulationConfig {
    return {
      iterations: 10000,
      seed: null,
      samplingMethod: "monte-carlo",
      confidenceLevel: 0.95,
      batchSize: 1000,
      executionMode: "worker",
    };
  }

  private calculateStd(values: number[]): number {
    if (values.length < 2) return 0;
    const mean = values.reduce((a, b) => a + b, 0) / values.length;
    const variance =
      values.reduce((sum, x) => sum + (x - mean) ** 2, 0) / (values.length - 1);
    return Math.sqrt(variance);
  }

  private calculateRankCorrelationMatrix(arrays: number[][]): number[][] {
    const n = arrays.length;
    const matrix: number[][] = Array.from({ length: n }, () =>
      Array(n).fill(1),
    );

    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const corr = this.spearmanRankCorrelation(arrays[i], arrays[j]);
        matrix[i][j] = corr;
        matrix[j][i] = corr;
      }
    }

    return matrix;
  }

  private spearmanRankCorrelation(x: number[], y: number[]): number {
    if (x.length !== y.length || x.length < 2) return 0;

    const n = x.length;
    const rx = this.rankArray(x);
    const ry = this.rankArray(y);

    const d2 = rx.reduce((sum, r, i) => sum + (r - ry[i]) ** 2, 0);
    return 1 - (6 * d2) / (n * (n * n - 1));
  }

  private rankArray(arr: number[]): number[] {
    const indexed = arr.map((v, i) => ({ value: v, index: i }));
    indexed.sort((a, b) => a.value - b.value);

    const ranks = new Array(arr.length);
    for (let i = 0; i < indexed.length; i++) {
      ranks[indexed[i].index] = i + 1;
    }
    return ranks;
  }

  private findWorstCase(
    results: ScenarioOutput[],
    riskComparison: Record<string, number[]>,
    outputComparison: ComparisonMetrics["outputComparison"],
  ): ComparisonMetrics["worstCase"] {
    const worstCase: ComparisonMetrics["worstCase"] = {};

    // For risk metrics, higher is worse (more risk)
    for (const [metric, values] of Object.entries(riskComparison)) {
      const maxIdx = values.indexOf(Math.max(...values));
      worstCase[metric] = {
        scenario: results[maxIdx].config.name,
        value: values[maxIdx],
      };
    }

    // For output metrics, depends on context - use max for losses, min for gains
    for (const [varId, metrics] of Object.entries(outputComparison)) {
      // Min is worst for mean (assuming losses are negative)
      const minMeanIdx = metrics.mean.indexOf(Math.min(...metrics.mean));
      worstCase[`${varId}_mean`] = {
        scenario: results[minMeanIdx].config.name,
        value: metrics.mean[minMeanIdx],
      };

      // Max is worst for VaR/CVaR
      const maxVarIdx = metrics.var95.indexOf(Math.max(...metrics.var95));
      worstCase[`${varId}_var95`] = {
        scenario: results[maxVarIdx].config.name,
        value: metrics.var95[maxVarIdx],
      };
    }

    return worstCase;
  }

  private findBestCase(
    results: ScenarioOutput[],
    riskComparison: Record<string, number[]>,
    outputComparison: ComparisonMetrics["outputComparison"],
  ): ComparisonMetrics["bestCase"] {
    const bestCase: ComparisonMetrics["bestCase"] = {};

    // For risk metrics, lower is better
    for (const [metric, values] of Object.entries(riskComparison)) {
      const minIdx = values.indexOf(Math.min(...values));
      bestCase[metric] = {
        scenario: results[minIdx].config.name,
        value: values[minIdx],
      };
    }

    // For output metrics
    for (const [varId, metrics] of Object.entries(outputComparison)) {
      const maxMeanIdx = metrics.mean.indexOf(Math.max(...metrics.mean));
      bestCase[`${varId}_mean`] = {
        scenario: results[maxMeanIdx].config.name,
        value: metrics.mean[maxMeanIdx],
      };

      const minVarIdx = metrics.var95.indexOf(Math.min(...metrics.var95));
      bestCase[`${varId}_var95`] = {
        scenario: results[minVarIdx].config.name,
        value: metrics.var95[minVarIdx],
      };
    }

    return bestCase;
  }
}

/**
 * Pre-defined scenario templates for common stress tests
 */
export const SCENARIO_TEMPLATES = {
  /** 2008 Financial Crisis approximation */
  financialCrisis2008: {
    name: "2008 Financial Crisis",
    description: "Equity -50%, Credit spreads +300bps, Volatility 3x",
    parameterOverrides: {
      equityReturn: -0.5,
      creditSpread: 0.03,
      volatilityMultiplier: 3,
      correlationIncrease: 0.3,
    },
    tags: ["historical", "crisis"],
  } as ScenarioConfig,

  /** COVID-19 Market Shock */
  covidShock2020: {
    name: "COVID-19 Shock (2020)",
    description: "Equity -35%, Volatility 4x, Liquidity crunch",
    parameterOverrides: {
      equityReturn: -0.35,
      volatilityMultiplier: 4,
      liquidityPremium: 0.02,
      correlationIncrease: 0.4,
    },
    tags: ["historical", "pandemic"],
  } as ScenarioConfig,

  /** Interest Rate Shock */
  rateShock: {
    name: "Interest Rate Shock (+200bps)",
    description: "Parallel yield curve shift up 200bps",
    parameterOverrides: {
      rateShift: 0.02,
      bondDurationImpact: -0.1,
      equityDiscountRate: 0.02,
    },
    tags: ["rates", "stress"],
  } as ScenarioConfig,

  /** High Inflation Scenario */
  highInflation: {
    name: "High Inflation (5%+)",
    description: "Persistent inflation, rising rates, real returns negative",
    parameterOverrides: {
      inflationRate: 0.05,
      realRateShift: -0.02,
      commodityReturn: 0.15,
      equityReturn: -0.1,
    },
    tags: ["inflation", "macro"],
  } as ScenarioConfig,

  /** Liquidity Crisis */
  liquidityCrisis: {
    name: "Liquidity Crisis",
    description: "Bid-ask spreads widen 10x, funding costs spike",
    parameterOverrides: {
      bidAskSpreadMultiplier: 10,
      fundingCostIncrease: 0.03,
      redemptionPressure: 0.2,
    },
    tags: ["liquidity", "stress"],
  } as ScenarioConfig,
};

/**
 * Creates a scenario config from a template with optional overrides
 */
export function createScenarioFromTemplate(
  template: ScenarioConfig,
  overrides: Partial<ScenarioConfig> = {},
): ScenarioConfig {
  return {
    ...template,
    ...overrides,
    parameterOverrides: {
      ...template.parameterOverrides,
      ...overrides.parameterOverrides,
    },
    variableOverrides: {
      ...template.variableOverrides,
      ...overrides.variableOverrides,
    },
    simulationConfig: {
      ...template.simulationConfig,
      ...overrides.simulationConfig,
    },
    tags: [...(template.tags ?? []), ...(overrides.tags ?? [])],
  };
}
