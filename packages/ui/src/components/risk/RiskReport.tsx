import React, { useMemo } from 'react';
import type { RiskMetrics, TailRiskMetrics, SimulationResults, OutputResults } from '@quanteon/core';
import { VaRCard } from './VaRCard';
import { CVaRCard } from './CVaRCard';
import { TailRiskChart } from './TailRiskChart';
import { ExceedanceChart } from './ExceedanceChart';
import { ScenarioComparison } from './ScenarioComparison';

export interface RiskReportProps {
  metrics: RiskMetrics;
  histogram?: HistogramData;
  simulationResults?: SimulationResults;
  outputResults?: OutputResults;
  scenarios?: ScenarioResult[];
  confidenceLevel?: number;
  className?: string;
  showCharts?: boolean;
  showScenarios?: boolean;
  compact?: boolean;
}

interface ScenarioResult {
  name: string;
  config: import('@quanteon/core').SimulationConfig;
  results: SimulationResults;
  riskMetrics: RiskMetrics;
}

interface HistogramData {
  bins: number[];
  counts: number[];
  density: number[];
  binWidth: number;
  binEdges: number[];
}

const DEFAULT_CONFIDENCE = 0.95;

function formatNumber(value: number, decimals = 4): string {
  if (Math.abs(value) >= 1000) {
    return value.toLocaleString(undefined, { minimumFractionDigits: decimals, maximumFractionDigits: decimals });
  }
  if (Math.abs(value) >= 1) {
    return value.toFixed(decimals);
  }
  if (value === 0) return '0';
  return value.toExponential(2);
}

function formatPercent(value: number, decimals = 2): string {
  return `${(value * 100).toFixed(decimals)}%`;
}

function getRiskLevel(varValue: number, cvarValue: number): { label: string; color: string; bgColor: string } {
  const ratio = varValue !== 0 ? cvarValue / varValue : 1;
  if (ratio >= 1.5) return { label: 'High', color: 'text-quanteon-error', bgColor: 'bg-quanteon-error/10 border-quanteon-error/30' };
  if (ratio >= 1.2) return { label: 'Moderate', color: 'text-quanteon-warning', bgColor: 'bg-quanteon-warning/10 border-quanteon-warning/30' };
  return { label: 'Low', color: 'text-quanteon-secondary', bgColor: 'bg-quanteon-secondary/10 border-quanteon-secondary/30' };
}

function getTailRiskSummary(tail: TailRiskMetrics | undefined): React.ReactNode {
  if (!tail) return <span className="text-quanteon-text-secondary">Not available</span>;

  return (
    <dl className="grid grid-cols-2 gap-3 text-sm">
      <div>
        <dt className="text-quanteon-text-secondary">Quantile 95%</dt>
        <dd className="text-quanteon-text-primary font-mono">{formatNumber(tail.quantile95)}</dd>
      </div>
      <div>
        <dt className="text-quanteon-text-secondary">Quantile 99%</dt>
        <dd className="text-quanteon-warning font-mono">{formatNumber(tail.quantile99)}</dd>
      </div>
      <div>
        <dt className="text-quanteon-text-secondary">Quantile 99.5%</dt>
        <dd className="text-quanteon-error font-mono">{formatNumber(tail.quantile995)}</dd>
      </div>
      <div>
        <dt className="text-quanteon-text-secondary">Max Loss</dt>
        <dd className="text-quanteon-error font-mono">{formatNumber(tail.maxLoss)}</dd>
      </div>
      <div>
        <dt className="text-quanteon-text-secondary">ES 95%</dt>
        <dd className="text-quanteon-warning font-mono">{formatNumber(tail.expectedShortfall95)}</dd>
      </div>
      <div>
        <dt className="text-quanteon-text-secondary">ES 99%</dt>
        <dd className="text-quanteon-error font-mono">{formatNumber(tail.expectedShortfall99)}</dd>
      </div>
    </dl>
  );
}

export function RiskReport({
  metrics,
  histogram,
  simulationResults,
  outputResults,
  scenarios,
  confidenceLevel = DEFAULT_CONFIDENCE,
  className = '',
  showCharts = true,
  showScenarios = true,
  compact = false,
}: RiskReportProps) {
  const riskLevel = useMemo(() => getRiskLevel(metrics.var, metrics.cvar), [metrics.var, metrics.cvar]);
  const exceedanceProb = metrics.probabilityOfExceedance ?? (1 - confidenceLevel);

  const summaryStats = useMemo(() => {
    const stats: Array<{ label: string; value: string; color?: string }> = [
      { label: 'VaR', value: formatNumber(metrics.var), color: 'text-quanteon-primary' },
      { label: 'CVaR (ES)', value: formatNumber(metrics.cvar), color: 'text-quanteon-warning' },
      { label: 'Exceedance Prob.', value: formatPercent(exceedanceProb), color: 'text-quanteon-text-secondary' },
      { label: 'Threshold', value: formatNumber(metrics.exceedanceThreshold), color: 'text-quanteon-text-secondary' },
    ];
    if (outputResults?.statistics) {
      stats.push(
        { label: 'Mean', value: formatNumber(outputResults.statistics.mean) },
        { label: 'Std Dev', value: formatNumber(outputResults.statistics.standardDeviation) },
        { label: 'Skewness', value: formatNumber(outputResults.statistics.skewness, 3) },
        { label: 'Kurtosis', value: formatNumber(outputResults.statistics.kurtosis, 3) }
      );
    }
    return stats;
  }, [metrics, outputResults]);

  if (compact) {
    return (
      <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-4 ${className}`}>
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-quanteon-text-primary font-semibold">Risk Report</h2>
          <span className={`px-2 py-1 rounded text-xs font-medium ${riskLevel.bgColor} ${riskLevel.color}`}>
            {riskLevel.label} Tail Risk
          </span>
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
          {summaryStats.map((stat, i) => (
            <div key={i} className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
              <div className="text-quanteon-text-secondary text-xs">{stat.label}</div>
              <div className={`text-lg font-mono font-semibold ${stat.color || ''}`}>{stat.value}</div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl overflow-hidden ${className}`}>
      <div className="p-4 border-b border-quanteon-border/50 bg-quanteon-bg-secondary/50 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-quanteon-text-primary text-xl font-semibold">Risk Analysis Report</h2>
          <p className="text-quanteon-text-secondary text-sm mt-1">
            Confidence Level: <span className="text-quanteon-text-primary font-mono">{Math.round(confidenceLevel * 100)}%</span>
            {simulationResults && (
              <>
                {' | '}
                Iterations: <span className="text-quanteon-text-primary font-mono">{simulationResults.iterationsCompleted.toLocaleString()}</span>
                {' | '}
                Time: <span className="text-quanteon-text-primary font-mono">{(simulationResults.executionTimeMs / 1000).toFixed(2)}s</span>
              </>
            )}
          </p>
        </div>
        <div className="flex items-center gap-3">
          <span className={`px-3 py-1 rounded-full text-sm font-medium ${riskLevel.bgColor} ${riskLevel.color}`}>
            Tail Risk: {riskLevel.label}
          </span>
        </div>
      </div>

      <div className="p-4 border-b border-quanteon-border/30">
        <h3 className="text-quanteon-text-primary font-medium mb-3">Key Metrics</h3>
        <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-6 gap-3">
          {summaryStats.map((stat, i) => (
            <div key={i} className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
              <div className="text-quanteon-text-secondary text-xs uppercase tracking-wider">{stat.label}</div>
              <div className={`text-lg font-mono font-semibold ${stat.color || 'text-quanteon-text-primary'}`}>{stat.value}</div>
            </div>
          ))}
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 p-4">
        <VaRCard metrics={metrics} confidenceLevel={confidenceLevel} />
        <CVaRCard metrics={metrics} confidenceLevel={confidenceLevel} />
      </div>

      {showCharts && histogram && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 px-4 pb-4">
          <TailRiskChart
            histogram={histogram}
            tailMetrics={metrics.tailRisk}
            varValue={metrics.var}
            cvarValue={metrics.cvar}
            confidenceLevel={confidenceLevel}
            height={300}
          />
          <ExceedanceChart
            histogram={histogram}
            confidenceLevel={confidenceLevel}
            height={300}
            varValue={metrics.var}
            showUncertaintyBand={true}
          />
        </div>
      )}

      {metrics.tailRisk && (
        <div className="px-4 pb-4 border-b border-quanteon-border/30">
          <h3 className="text-quanteon-text-primary font-medium mb-3">Tail Risk Metrics</h3>
          <div className="bg-quanteon-bg-secondary rounded-lg p-4 border border-quanteon-border/50">
            {getTailRiskSummary(metrics.tailRisk)}
          </div>
        </div>
      )}

      {showScenarios && scenarios && scenarios.length > 1 && (
        <div className="p-4">
          <h3 className="text-quanteon-text-primary font-medium mb-3">Scenario Comparison</h3>
          <ScenarioComparison scenarios={scenarios} />
        </div>
      )}

      {outputResults && (
        <div className="px-4 pb-4 border-b border-quanteon-border/30">
          <h3 className="text-quanteon-text-primary font-medium mb-3">Descriptive Statistics</h3>
          <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-6 gap-3">
            <StatCard label="Count" value={outputResults.statistics.count.toLocaleString()} />
            <StatCard label="Mean" value={formatNumber(outputResults.statistics.mean)} />
            <StatCard label="Median" value={formatNumber(outputResults.statistics.median)} />
            <StatCard label="Std Dev" value={formatNumber(outputResults.statistics.standardDeviation)} />
            <StatCard label="Variance" value={formatNumber(outputResults.statistics.variance)} />
            <StatCard label="Std Error" value={formatNumber(outputResults.statistics.standardError)} />
            <StatCard label="Min" value={formatNumber(outputResults.statistics.min)} color="text-quanteon-secondary" />
            <StatCard label="Max" value={formatNumber(outputResults.statistics.max)} color="text-quanteon-warning" />
            <StatCard label="Q1" value={formatNumber(outputResults.statistics.q1)} />
            <StatCard label="Q3" value={formatNumber(outputResults.statistics.q3)} />
            <StatCard label="IQR" value={formatNumber(outputResults.statistics.iqr)} />
            <StatCard label="Skewness" value={formatNumber(outputResults.statistics.skewness, 3)} />
            <StatCard label="Kurtosis" value={formatNumber(outputResults.statistics.kurtosis, 3)} />
            <StatCard
              label={`CI ${Math.round((outputResults.statistics.confidenceInterval.level || 0.95) * 100)}%`}
              value={ `[${formatNumber(outputResults.statistics.confidenceInterval.lower)}, ${formatNumber(outputResults.statistics.confidenceInterval.upper)}]` }
              color="text-quanteon-primary"
            />
          </div>
        </div>
      )}

      <div className="p-4 bg-quanteon-bg-secondary/50 border-t border-quanteon-border/30">
        <h3 className="text-quanteon-text-primary font-medium mb-2">Interpretation & Guidance</h3>
        <div className="space-y-2 text-sm text-quanteon-text-secondary leading-relaxed">
          <p>
            <strong className="text-quanteon-text-primary">Value at Risk (VaR):</strong> At the {Math.round(confidenceLevel * 100)}% confidence level,
            losses are not expected to exceed {formatNumber(metrics.var)}. This means in {Math.round((1 - confidenceLevel) * 100)}% of cases,
            losses could be larger.
          </p>
          <p>
            <strong className="text-quanteon-text-primary">Conditional VaR (CVaR):</strong> Given that losses exceed the VaR threshold,
            the expected average loss is {formatNumber(metrics.cvar)}. The CVaR/VaR ratio of {(metrics.cvar / (metrics.var || 1)).toFixed(2)}x
            indicates {riskLevel.label.toLowerCase()} tail risk.
          </p>
          <p>
            <strong className="text-quanteon-text-primary">Exceedance Probability:</strong> The probability of exceeding the threshold
            {formatNumber(metrics.exceedanceThreshold)} is {formatPercent(metrics.probabilityOfExceedance ?? (1 - confidenceLevel))}.
          </p>
          {metrics.tailRisk && (
            <p>
              <strong className="text-quanteon-text-primary">Tail Risk:</strong> The 99% quantile is {formatNumber(metrics.tailRisk.quantile99)}
              and the maximum observed loss is {formatNumber(metrics.tailRisk.maxLoss)}. Expected shortfall at 99% is {formatNumber(metrics.tailRisk.expectedShortfall99)}.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}

function StatCard({ label, value, color = 'text-quanteon-text-primary' }: { label: string; value: string; color?: string }) {
  return (
    <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
      <div className="text-quanteon-text-secondary text-xs uppercase tracking-wider">{label}</div>
      <div className={`text-base font-mono font-semibold ${color}`}>{value}</div>
    </div>
  );
}

export default RiskReport;