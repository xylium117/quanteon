import React from 'react';
import type { RiskMetrics } from '@quanteon/core';

export interface VaRCardProps {
  metrics: RiskMetrics;
  confidenceLevel?: number;
  label?: string;
  className?: string;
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

function getConfidenceLabel(level: number): string {
  return `${Math.round(level * 100)}%`;
}

function getInterpretation(varValue: number, confidenceLevel: number): string {
  const confidence = Math.round(confidenceLevel * 100);
  if (varValue <= 0) {
    return `There is a ${confidence}% probability that losses will not exceed ${formatNumber(Math.abs(varValue))} (i.e., a gain is expected).`;
  }
  return `There is a ${confidence}% probability that losses will not exceed ${formatNumber(varValue)}. In the worst ${100 - confidence}% of cases, losses could be larger.`;
}

export function VaRCard({
  metrics,
  confidenceLevel = DEFAULT_CONFIDENCE,
  label = 'Value at Risk (VaR)',
  className = '',
}: VaRCardProps) {
  const varValue = metrics.var;
  const ciLower = metrics.tailRisk?.quantile95 ?? varValue * 0.9;
  const ciUpper = metrics.tailRisk?.quantile99 ?? varValue * 1.1;

  return (
    <div
      className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-6 transition-all duration-300 hover:border-quanteon-primary/50 ${className}`}
      role="region"
      aria-label={`${label} card`}
    >
      <div className="flex items-start justify-between gap-4 mb-4">
        <div className="flex-1 min-w-0">
          <h3 className="text-quanteon-text-primary text-lg font-semibold truncate">{label}</h3>
          <p className="text-quanteon-text-secondary text-sm mt-1">
            Confidence: <span className="text-quanteon-text-primary font-mono">{getConfidenceLabel(confidenceLevel)}</span>
          </p>
        </div>
        <div className="flex-shrink-0 w-12 h-12 rounded-lg bg-quanteon-primary/10 flex items-center justify-center">
          <svg
            className="w-6 h-6 text-quanteon-primary"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v14a2 2 0 01-2 2h-2a2 2 0 01-2-2z"
            />
          </svg>
        </div>
      </div>

      <div className="space-y-6">
        <div className="bg-quanteon-bg-secondary rounded-lg p-4 border border-quanteon-border/50">
          <div className="flex items-baseline justify-between gap-4 flex-wrap">
            <div>
              <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">VaR Value</span>
              <span className="text-3xl font-bold font-mono text-quanteon-text-primary tabular-nums">
                {formatNumber(varValue)}
              </span>
            </div>
            <div className="text-right flex-shrink-0">
              <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">CI ({getConfidenceLabel(confidenceLevel)})</span>
              <div className="font-mono text-sm text-quanteon-text-secondary">
                [{formatNumber(ciLower)}, {formatNumber(ciUpper)}]
              </div>
            </div>
          </div>
        </div>

        <div className="space-y-3">
          <div className="flex items-center justify-between text-sm">
            <span className="text-quanteon-text-secondary">Confidence Level</span>
            <span className="text-quanteon-text-primary font-mono">{getConfidenceLabel(confidenceLevel)}</span>
          </div>
          <div className="flex items-center justify-between text-sm">
            <span className="text-quanteon-text-secondary">Exceedance Probability</span>
            <span className="text-quanteon-text-primary font-mono">
              {(1 - confidenceLevel) * 100}%
            </span>
          </div>
          <div className="flex items-center justify-between text-sm">
            <span className="text-quanteon-text-secondary">Tail Risk (ES 95%)</span>
            <span className="text-quanteon-warning font-mono">
              {metrics.tailRisk?.expectedShortfall95 !== undefined
                ? formatNumber(metrics.tailRisk.expectedShortfall95)
                : '—'}
            </span>
          </div>
        </div>

        <div className="pt-4 border-t border-quanteon-border/30">
          <p className="text-quanteon-text-secondary text-sm leading-relaxed">
            {getInterpretation(varValue, confidenceLevel)}
          </p>
        </div>
      </div>
    </div>
  );
}

export default VaRCard;