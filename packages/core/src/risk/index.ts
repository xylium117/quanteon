/**
 * Risk Analysis Engine - Main Entry Point
 *
 * Orchestrates VaR, CVaR, Tail Risk, and Scenario Analysis
 * Provides a unified RiskAnalyzer class for comprehensive risk assessment.
 */

// Re-export all modules
export * from "./var";
export * from "./cvar";
export * from "./scenarios";
export * from "./tail";

import type {
  SimulationConfig,
  SimulationResults,
  RiskMetrics,
  TailRiskMetrics,
  OutputResults,
} from "../types";
import {
  calculateVaR,
  calculateVaRHistorical,
  calculateVaRParametric,
  VaRResult,
  VaROptions,
} from "./var";
import {
  calculateCVaR,
  calculateCVaRWithCI,
  calculateES,
  CVaRResult,
  CVaROptions,
} from "./cvar";
import {
  ScenarioEngine,
  ScenarioConfig,
  ScenarioOutput,
  ScenarioComparisonMetrics,
  SCENARIO_TEMPLATES,
  createScenarioFromTemplate,
} from "./scenarios";
import {
  TailRiskMetricsCalculator,
  TailRiskResult,
  TailRiskOptions,
  GPDResult,
  calculateTailRiskMetrics,
  calculateQuantile,
  calculateExpectedShortfall,
  calculateMaxLoss,
  calculateHillEstimator,
  fitGPD,
} from "./tail";

/**
 * Configuration for RiskAnalyzer
 */
export interface RiskAnalyzerConfig {
  /** Default confidence level for risk metrics */
  defaultConfidence?: number;
  /** Bootstrap samples for confidence intervals */
  bootstrapSamples?: number;
  /** Enable GPD tail modeling */
  enableGPD?: boolean;
  /** GPD threshold quantile */
  gpdThreshold?: number;
}

/**
 * Comprehensive risk analysis result
 */
export interface RiskAnalysisResult {
  /** VaR results */
  var: VaRResult;
  /** CVaR/ES results */
  cvar: CVaRResult;
  /** Tail risk metrics */
  tailRisk: TailRiskResult;
  /** Aggregated risk metrics (compatible with types) */
  metrics: RiskMetrics;
  /** Sample statistics */
  descriptiveStats: DescriptiveStatistics;
}

/**
 * Descriptive statistics for a sample
 */
export interface DescriptiveStatistics {
  count: number;
  mean: number;
  median: number;
  variance: number;
  standardDeviation: number;
  standardError: number;
  min: number;
  max: number;
  q1: number;
  q3: number;
  iqr: number;
  skewness: number;
  kurtosis: number;
  percentiles: Record<number, number>;
}

/**
 * Main RiskAnalyzer class - orchestrates all risk calculations
 */
export class RiskAnalyzer {
  private config: Required<RiskAnalyzerConfig>;

  constructor(config: RiskAnalyzerConfig = {}) {
    this.config = {
      defaultConfidence: config.defaultConfidence ?? 0.95,
      bootstrapSamples: config.bootstrapSamples ?? 1000,
      enableGPD: config.enableGPD ?? true,
      gpdThreshold: config.gpdThreshold ?? 0.95,
    };
  }

  /**
   * Performs comprehensive risk analysis on a sample of P&L values
   */
  analyze(samples: number[], confidence?: number): RiskAnalysisResult {
    const cl = confidence ?? this.config.defaultConfidence;

    if (samples.length === 0) {
      throw new Error("Cannot analyze empty sample array");
    }

    // VaR with confidence intervals
    const varResult = calculateVaR(samples, cl, {
      confidence: cl,
      bootstrapSamples: this.config.bootstrapSamples,
    });

    // CVaR with confidence intervals
    const cvarResult = calculateCVaRWithCI(samples, cl, {
      confidence: cl,
      bootstrapSamples: this.config.bootstrapSamples,
    });

    // Tail risk analysis
    const tailCalculator = new TailRiskMetricsCalculator(samples);
    const tailRisk = tailCalculator.analyze({
      confidenceLevels: [0.9, 0.95, 0.99, 0.995],
      gpdThreshold: this.config.gpdThreshold,
    });

    // Descriptive statistics
    const descriptiveStats = this.calculateDescriptiveStats(samples);

    // Aggregate metrics
    const metrics: RiskMetrics = {
      var: varResult.var,
      cvar: cvarResult.cvar,
      probabilityOfExceedance: 1 - cl,
      exceedanceThreshold: -varResult.var,
      tailRisk: tailRisk.metrics,
    };

    return {
      var: varResult,
      cvar: cvarResult,
      tailRisk,
      metrics,
      descriptiveStats,
    };
  }

  /**
   * Quick VaR calculation (historical method)
   */
  calculateVaR(
    samples: number[],
    confidence: number = this.config.defaultConfidence,
  ): number {
    return calculateVaRHistorical(samples, confidence);
  }

  /**
   * Quick CVaR/ES calculation (historical method)
   */
  calculateCVaR(
    samples: number[],
    confidence: number = this.config.defaultConfidence,
  ): number {
    return calculateCVaR(samples, confidence);
  }

  /**
   * Quick ES calculation (alias for CVaR)
   */
  calculateES(
    samples: number[],
    confidence: number = this.config.defaultConfidence,
  ): number {
    return calculateES(samples, confidence);
  }

  /**
   * Parametric VaR assuming normal distribution
   */
  calculateVaRParametric(
    mean: number,
    std: number,
    confidence: number = this.config.defaultConfidence,
  ): number {
    return calculateVaRParametric(mean, std, confidence);
  }

  /**
   * Calculates tail risk metrics
   */
  calculateTailRiskMetrics(samples: number[]): TailRiskMetrics {
    return calculateTailRiskMetrics(samples);
  }

  /**
   * Runs scenario analysis using the ScenarioEngine
   */
  createScenarioEngine(baseModel: ScenarioEngine["baseModel"]): ScenarioEngine {
    return new ScenarioEngine(baseModel);
  }

  /**
   * Stress tests a portfolio using pre-defined scenarios
   */
  async runStressTests(
    baseModel: ScenarioEngine["baseModel"],
    baseConfig: SimulationConfig,
  ): Promise<ScenarioOutput[]> {
    const engine = new ScenarioEngine(baseModel);
    return engine.runStressTests(baseConfig, Object.values(SCENARIO_TEMPLATES));
  }

  /**
   * Compares risk across multiple sample sets (e.g., different portfolios)
   */
  comparePortfolios(
    portfolios: Map<string, number[]>,
    confidence: number = this.config.defaultConfidence,
  ): Map<string, RiskAnalysisResult> {
    const results = new Map<string, RiskAnalysisResult>();

    for (const [name, samples] of portfolios) {
      results.set(name, this.analyze(samples, confidence));
    }

    return results;
  }

  /**
   * Generates a risk report from analysis results
   */
  generateReport(
    result: RiskAnalysisResult,
    portfolioName: string = "Portfolio",
  ): string {
    const lines: string[] = [
      `# Risk Analysis Report: ${portfolioName}`,
      "",
      `Generated: ${new Date().toISOString()}`,
      `Sample Size: ${result.descriptiveStats.count}`,
      `Confidence Level: ${(result.var.confidence * 100).toFixed(1)}%`,
      "",
      "## Summary Risk Metrics",
      "",
      "| Metric | Value |",
      "|--------|-------|",
      `| VaR (${(result.var.confidence * 100).toFixed(1)}%) | ${result.var.var.toFixed(4)} |`,
      `| VaR CI | [${result.var.ciLower.toFixed(4)}, ${result.var.ciUpper.toFixed(4)}] |`,
      `| CVaR/ES (${(result.cvar.confidence * 100).toFixed(1)}%) | ${result.cvar.cvar.toFixed(4)} |`,
      `| CVaR CI | [${result.cvar.ciLower.toFixed(4)}, ${result.cvar.ciUpper.toFixed(4)}] |`,
      `| Max Loss | ${result.tailRisk.maxLoss.toFixed(4)} |`,
      `| Tail Index (Hill) | ${result.tailRisk.hillTailIndex.toFixed(4)} ± ${result.tailRisk.hillStandardError.toFixed(4)} |`,
      "",
      "## Tail Risk Details",
      "",
      "| Quantile | VaR | ES |",
      "|----------|-----|----|",
    ];

    for (const [cl, q] of result.tailRisk.quantiles) {
      const es = result.tailRisk.expectedShortfall.get(cl) ?? 0;
      lines.push(
        `| ${(cl * 100).toFixed(1)}% | ${q.toFixed(4)} | ${es.toFixed(4)} |`,
      );
    }

    if (result.tailRisk.gpdFit) {
      const gpd = result.tailRisk.gpdFit;
      lines.push(
        "",
        "## Generalized Pareto Fit",
        "",
        `| Parameter | Value | Std Error |`,
        `|-----------|-------|-----------|`,
        `| Shape (ξ) | ${gpd.shape.toFixed(4)} | ${gpd.standardErrors.shape.toFixed(4)} |`,
        `| Scale (β) | ${gpd.scale.toFixed(4)} | ${gpd.standardErrors.scale.toFixed(4)} |`,
        `| Threshold | ${gpd.threshold.toFixed(4)} | - |`,
        `| Exceedances | ${gpd.exceedances} | - |`,
        `| GOF p-value | ${gpd.gofPValue.toFixed(4)} | - |`,
        `| Reliable | ${gpd.isReliable ? "Yes" : "No"} | - |`,
        "",
      );
    }

    lines.push(
      "## Descriptive Statistics",
      "",
      "| Statistic | Value |",
      "|-----------|-------|",
      `| Mean | ${result.descriptiveStats.mean.toFixed(4)} |`,
      `| Median | ${result.descriptiveStats.median.toFixed(4)} |`,
      `| Std Dev | ${result.descriptiveStats.standardDeviation.toFixed(4)} |`,
      `| Skewness | ${result.descriptiveStats.skewness.toFixed(4)} |`,
      `| Excess Kurtosis | ${result.descriptiveStats.kurtosis.toFixed(4)} |`,
      `| Min | ${result.descriptiveStats.min.toFixed(4)} |`,
      `| Max | ${result.descriptiveStats.max.toFixed(4)} |`,
      `| Q1 | ${result.descriptiveStats.q1.toFixed(4)} |`,
      `| Q3 | ${result.descriptiveStats.q3.toFixed(4)} |`,
    );

    return lines.join("\n");
  }

  /**
   * Calculates descriptive statistics for a sample
   */
  private calculateDescriptiveStats(samples: number[]): DescriptiveStatistics {
    const n = samples.length;
    const sorted = [...samples].sort((a, b) => a - b);
    const mean = samples.reduce((a, b) => a + b, 0) / n;

    // Variance (sample)
    const variance =
      samples.reduce((sum, x) => sum + (x - mean) ** 2, 0) / (n - 1);
    const std = Math.sqrt(variance);
    const se = std / Math.sqrt(n);

    // Median
    const median =
      n % 2 === 0
        ? (sorted[n / 2 - 1] + sorted[n / 2]) / 2
        : sorted[Math.floor(n / 2)];

    // Quartiles
    const q1 = this.quantile(sorted, 0.25);
    const q3 = this.quantile(sorted, 0.75);
    const iqr = q3 - q1;

    // Skewness and kurtosis
    const skew =
      samples.reduce((sum, x) => sum + ((x - mean) / std) ** 3, 0) / n;
    const kurt =
      samples.reduce((sum, x) => sum + ((x - mean) / std) ** 4, 0) / n - 3;

    // Percentiles
    const percentiles: Record<number, number> = {};
    for (const p of [
      0.01, 0.05, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99, 0.995,
    ]) {
      percentiles[p] = this.quantile(sorted, p);
    }

    return {
      count: n,
      mean,
      median,
      variance,
      standardDeviation: std,
      standardError: se,
      min: sorted[0],
      max: sorted[n - 1],
      q1,
      q3,
      iqr,
      skewness: skew,
      kurtosis: kurt,
      percentiles,
    };
  }

  /**
   * Linear interpolation quantile
   */
  private quantile(sorted: number[], p: number): number {
    const index = p * (sorted.length - 1);
    const lower = Math.floor(index);
    const upper = Math.ceil(index);
    const weight = index - lower;

    if (lower === upper) return sorted[lower];
    return sorted[lower] * (1 - weight) + sorted[upper] * weight;
  }

  /**
   * Updates analyzer configuration
   */
  setConfig(config: Partial<RiskAnalyzerConfig>): void {
    this.config = { ...this.config, ...config };
  }

  /**
   * Gets current configuration
   */
  getConfig(): Required<RiskAnalyzerConfig> {
    return { ...this.config };
  }
}

/**
 * Default risk analyzer instance
 */
export const defaultRiskAnalyzer = new RiskAnalyzer();

/**
 * Quick analysis function using default settings
 */
export function analyzeRisk(
  samples: number[],
  confidence?: number,
): RiskAnalysisResult {
  return defaultRiskAnalyzer.analyze(samples, confidence);
}

/**
 * Quick VaR calculation using default analyzer
 */
export function quickVaR(samples: number[], confidence?: number): number {
  return defaultRiskAnalyzer.calculateVaR(samples, confidence);
}

/**
 * Quick CVaR calculation using default analyzer
 */
export function quickCVaR(samples: number[], confidence?: number): number {
  return defaultRiskAnalyzer.calculateCVaR(samples, confidence);
}
