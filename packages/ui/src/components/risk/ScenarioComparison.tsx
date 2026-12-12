import React, { useMemo } from 'react';
import type { ScenarioResult, RiskMetrics } from '@quanteon/core';

export interface ScenarioComparisonProps {
  scenarios: ScenarioResult[];
  selectedMetrics?: (keyof RiskMetrics)[];
  className?: string;
  onScenarioSelect?: (scenario: ScenarioResult) => void;
}

const DEFAULT_METRICS: (keyof RiskMetrics)[] = [
  'var',
  'cvar',
  'probabilityOfExceedance',
  'exceedanceThreshold',
];

const METRIC_LABELS: Record<string, string> = {
  var: 'VaR',
  cvar: 'CVaR (ES)',
  probabilityOfExceedance: 'P(Exceedance)',
  exceedanceThreshold: 'Threshold',
  'tailRisk.quantile95': 'Quantile 95%',
  'tailRisk.quantile99': 'Quantile 99%',
  'tailRisk.quantile995': 'Quantile 99.5%',
  'tailRisk.maxLoss': 'Max Loss',
  'tailRisk.expectedShortfall95': 'ES 95%',
  'tailRisk.expectedShortfall99': 'ES 99%',
};

const METRIC_FORMATTERS: Record<string, (value: number) => string> = {
  var: (v) => formatNumber(v),
  cvar: (v) => formatNumber(v),
  probabilityOfExceedance: (v) => `${(v * 100).toFixed(2)}%`,
  exceedanceThreshold: (v) => formatNumber(v),
  'tailRisk.quantile95': (v) => formatNumber(v),
  'tailRisk.quantile99': (v) => formatNumber(v),
  'tailRisk.quantile995': (v) => formatNumber(v),
  'tailRisk.maxLoss': (v) => formatNumber(v),
  'tailRisk.expectedShortfall95': (v) => formatNumber(v),
  'tailRisk.expectedShortfall99': (v) => formatNumber(v),
};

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

function getNestedValue(obj: unknown, path: string): unknown {
  return path.split('.').reduce((o, k) => (o as Record<string, unknown>)?.[k], obj);
}

function getMetricColor(metric: string, value: number, allValues: number[]): string {
  if (allValues.length < 2) return 'text-quanteon-text-primary';
  const min = Math.min(...allValues);
  const max = Math.max(...allValues);
  if (max === min) return 'text-quanteon-text-primary';

  const normalized = (value - min) / (max - min);

  if (['var', 'cvar', 'exceedanceThreshold', 'tailRisk.maxLoss'].includes(metric)) {
    return normalized > 0.6 ? 'text-quanteon-error' : normalized > 0.3 ? 'text-quanteon-warning' : 'text-quanteon-secondary';
  }
  if (['probabilityOfExceedance'].includes(metric)) {
    return normalized > 0.6 ? 'text-quanteon-error' : normalized > 0.3 ? 'text-quanteon-warning' : 'text-quanteon-secondary';
  }
  return 'text-quanteon-text-primary';
}

export function ScenarioComparison({
  scenarios,
  selectedMetrics = DEFAULT_METRICS,
  className = '',
  onScenarioSelect,
}: ScenarioComparisonProps) {
  const metricsToShow = useMemo(() => {
    const allMetricKeys = new Set<string>([
      ...selectedMetrics,
      'tailRisk.quantile95',
      'tailRisk.quantile99',
      'tailRisk.maxLoss',
      'tailRisk.expectedShortfall95',
    ]);
    return Array.from(allMetricKeys);
  }, [selectedMetrics]);

  const metricValues = useMemo(() => {
    const values: Record<string, number[]> = {};
    metricsToShow.forEach((metric) => {
      values[metric] = scenarios.map((s) => {
        const val = getNestedValue(s.riskMetrics, metric);
        return typeof val === 'number' ? val : 0;
      });
    });
    return values;
  }, [scenarios, metricsToShow]);

  if (scenarios.length === 0) {
    return (
      <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-8 text-center ${className}`}>
        <svg className="w-12 h-12 mx-auto text-quanteon-text-secondary/50 mb-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1.5} d="M9 17v-2m3 2v-4m3 4v-6m2 10H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
        </svg>
        <p className="text-quanteon-text-secondary">No scenarios to compare</p>
      </div>
    );
  }

  const getColor = (metric: string, value: number) => getMetricColor(metric, value, metricValues[metric] || []);

  return (
    <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl overflow-hidden ${className}`}>
      <div className="p-4 border-b border-quanteon-border/50">
        <h3 className="text-quanteon-text-primary text-lg font-semibold">Scenario Comparison</h3>
        <p className="text-quanteon-text-secondary text-sm mt-1">
          {scenarios.length} scenario{scenarios.length !== 1 ? 's' : ''} compared
        </p>
      </div>

      <div className="overflow-x-auto">
        <table className="w-full text-sm" role="table">
          <thead>
            <tr className="bg-quanteon-bg-secondary border-b border-quanteon-border/50">
              <th className="px-4 py-3 text-left text-quanteon-text-secondary font-medium uppercase tracking-wider text-xs">
                Metric
              </th>
              {scenarios.map((scenario, idx) => (
                <th
                  key={scenario.name}
                  className="px-4 py-3 text-center text-quanteon-text-primary font-medium"
                  scope="col"
                >
                  <button
                    onClick={() => onScenarioSelect?.(scenario)}
                    className="w-full px-2 py-1 rounded hover:bg-quanteon-bg-elevated transition-colors focus:outline-none focus:ring-2 focus:ring-quanteon-primary"
                    aria-label={scenario.name}
                  >
                    <span className="font-mono text-xs bg-quanteon-bg-tertiary px-2 py-0.5 rounded">
                      {idx + 1}
                    </span>
                    <span className="block truncate max-w-[120px] ml-auto mr-auto mt-1">{scenario.name}</span>
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {metricsToShow.map((metricKey) => {
              const label = METRIC_LABELS[metricKey] || metricKey;
              const formatter = METRIC_FORMATTERS[metricKey] || formatNumber;
              const values = scenarios.map((s) => {
                const val = getNestedValue(s.riskMetrics, metricKey);
                return typeof val === 'number' ? val : 0;
              });
              const minVal = Math.min(...values);
              const maxVal = Math.max(...values);

              return (
                <tr
                  key={metricKey}
                  className="border-b border-quanteon-border/30 hover:bg-quanteon-bg-secondary/50 transition-colors"
                >
                  <td className="px-4 py-3 text-quanteon-text-secondary font-medium whitespace-nowrap">
                    {label}
                  </td>
                  {scenarios.map((scenario, idx) => {
                    const val = getNestedValue(scenario.riskMetrics, metricKey);
                    const numVal = typeof val === 'number' ? val : 0;
                    const isExtreme = values.length > 1 && (numVal === minVal || numVal === maxVal);

                    return (
                      <td
                        key={`${scenario.name}-${metricKey}`}
                        className="px-4 py-3 text-center font-mono"
                      >
                        <span className={`${getColor(metricKey, numVal)} ${isExtreme ? 'font-bold' : ''}`}>
                          {formatter(numVal)}
                        </span>
                        {isExtreme && values.length > 1 && (
                          <span
                            className={`ml-1 text-xs ${
                              numVal === minVal ? 'text-quanteon-secondary' : 'text-quanteon-error'
                            }`}
                            aria-label={numVal === minVal ? 'Minimum' : 'Maximum'}
                          >
                            {numVal === minVal ? '▼' : '▲'}
                          </span>
                        )}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      <div className="p-4 border-t border-quanteon-border/50 bg-quanteon-bg-secondary/50">
        <div className="flex flex-wrap gap-2 text-xs text-quanteon-text-secondary">
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded bg-quanteon-error"></span> Higher risk
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded bg-quanteon-warning"></span> Moderate risk
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded bg-quanteon-secondary"></span> Lower risk
          </span>
          <span className="flex items-center gap-1 ml-auto">
            ▲ Max &nbsp; ▼ Min
          </span>
        </div>
      </div>
    </div>
  );
}

export default ScenarioComparison;