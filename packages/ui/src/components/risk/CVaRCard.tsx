import React from 'react';
import type { RiskMetrics } from '@quanteon/core';

export interface CVaRCardProps {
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

function getComparisonText(varValue: number, cvarValue: number): string {
  const ratio = varValue !== 0 ? cvarValue / varValue : 0;
  const diff = cvarValue - varValue;
  const diffPct = varValue !== 0 ? (diff / Math.abs(varValue)) * 100 : 0;

  if (ratio >= 1.5) {
    return `CVaR is ${ratio.toFixed(2)}x VaR (${diffPct.toFixed(1)}% higher). Significant tail risk — extreme losses are substantially worse than VaR suggests.`;
  }
  if (ratio >= 1.2) {
    return `CVaR is ${ratio.toFixed(2)}x VaR (${diffPct.toFixed(1)}% higher). Moderate tail risk — losses beyond VaR are meaningfully larger.`;
  }
  if (ratio >= 1.0) {
    return `CVaR is ${ratio.toFixed(2)}x VaR (${diffPct.toFixed(1)}% higher). Light tail risk — losses beyond VaR are slightly larger.`;
  }
  return `CVaR (${formatNumber(cvarValue)}) is less than VaR (${formatNumber(varValue)}). This is unusual and may indicate a calculation issue or negative skew.`;
}

export function CVaRCard({
  metrics,
  confidenceLevel = DEFAULT_CONFIDENCE,
  label = 'Conditional VaR (CVaR / Expected Shortfall)',
  className = '',
}: CVaRCardProps) {
  const varValue = metrics.var;
  const cvarValue = metrics.cvar;
  const es95 = metrics.tailRisk?.expectedShortfall95 ?? cvarValue;
  const es99 = metrics.tailRisk?.expectedShortfall99;
  const ratio = varValue !== 0 ? cvarValue / varValue : 0;
  const diff = cvarValue - varValue;
  const diffPct = varValue !== 0 ? (diff / Math.abs(varValue)) * 100 : 0;

  return (
    <div
      className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-6 transition-all duration-300 hover:border-quanteon-warning/50 ${className}`}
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
        <div className="flex-shrink-0 w-12 h-12 rounded-lg bg-quanteon-warning/10 flex items-center justify-center">
          <svg
            className="w-6 h-6 text-quanteon-warning"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              strokeLinecap="round"
              strokeLinejoin="round"
              strokeWidth={2}
              d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"
            />
          </svg>
        </div>
      </div>

      <div className="space-y-6">
        <div className="bg-quanteon-bg-secondary rounded-lg p-4 border border-quanteon-border/50">
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
            <div className="text-center sm:text-left">
              <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">CVaR (ES)</span>
              <span className="text-3xl font-bold font-mono text-quanteon-warning tabular-nums">
                {formatNumber(cvarValue)}
              </span>
            </div>
            <div className="text-center sm:text-left">
              <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">VaR</span>
              <span className="text-2xl font-bold font-mono text-quanteon-text-primary tabular-nums">
                {formatNumber(varValue)}
              </span>
            </div>
            <div className="text-center sm:text-left">
              <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">Ratio (CVaR/VaR)</span>
              <span className="text-2xl font-bold font-mono text-quanteon-highlight tabular-nums">
                {ratio.toFixed(2)}x
              </span>
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div className="bg-quanteon-bg-secondary rounded-lg p-4 border border-quanteon-border/50 text-center">
            <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">Difference (CVaR - VaR)</span>
            <span className="text-xl font-bold font-mono text-quanteon-warning tabular-nums">
              {diff >= 0 ? '+' : ''}{formatNumber(diff)}
            </span>
            <span className="text-quanteon-text-secondary text-sm ml-2">({diffPct >= 0 ? '+' : ''}{diffPct.toFixed(1)}%)</span>
          </div>
          <div className="bg-quanteon-bg-secondary rounded-lg p-4 border border-quanteon-border/50 text-center">
            <span className="text-quanteon-text-secondary text-xs uppercase tracking-wider block mb-1">ES at 99%</span>
            <span className="text-xl font-bold font-mono text-quanteon-error tabular-nums">
              {es99 !== undefined ? formatNumber(es99) : '—'}
            </span>
          </div>
        </div>

        <div className="space-y-3 text-sm">
          <div className="flex items-center justify-between">
            <span className="text-quanteon-text-secondary">Tail Weight Indicator</span>
            <span
              className={`font-mono px-2 py-1 rounded ${
                ratio >= 1.5 ? 'bg-quanteon-error/20 text-quanteon-error' :
                ratio >= 1.2 ? 'bg-quanteon-warning/20 text-quanteon-warning' :
                'bg-quanteon-secondary/20 text-quanteon-secondary'
              }`}
            >
              {ratio >= 1.5 ? 'Heavy Tail' : ratio >= 1.2 ? 'Moderate Tail' : 'Light Tail'}
            </span>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-quanteon-text-secondary">Expected Shortfall (95%)</span>
            <span className="text-quanteon-text-primary font-mono">{formatNumber(es95)}</span>
          </div>
        </div>

        <div className="pt-4 border-t border-quanteon-border/30">
          <p className="text-quanteon-text-secondary text-sm leading-relaxed">
            {getComparisonText(varValue, cvarValue)}
          </p>
        </div>
      </div>
    </div>
  );
}

export default CVaRCard;