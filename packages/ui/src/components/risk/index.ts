/**
 * Risk Analysis UI Components
 *
 * A collection of React components for visualizing and analyzing
 * financial risk metrics including VaR, CVaR, tail risk, and exceedance probabilities.
 */

export { VaRCard, default as VaRCardDefault } from './VaRCard';
export type { VaRCardProps } from './VaRCard';

export { CVaRCard, default as CVaRCardDefault } from './CVaRCard';
export type { CVaRCardProps } from './CVaRCard';

export { ScenarioComparison, default as ScenarioComparisonDefault } from './ScenarioComparison';
export type { ScenarioComparisonProps } from './ScenarioComparison';

export { TailRiskChart, default as TailRiskChartDefault } from './TailRiskChart';
export type { TailRiskChartProps } from './TailRiskChart';

export { ExceedanceChart, default as ExceedanceChartDefault } from './ExceedanceChart';
export type { ExceedanceChartProps } from './ExceedanceChart';

export { RiskReport, default as RiskReportDefault } from './RiskReport';
export type { RiskReportProps } from './RiskReport';

// Re-export types for convenience
export type {
  RiskMetrics,
  TailRiskMetrics,
  ScenarioResult,
  SimulationResults,
  OutputResults,
  DescriptiveStatistics,
  HistogramData,
} from '@quanteon/core';