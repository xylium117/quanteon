import React, { useMemo, useRef, useEffect, useState } from 'react';
import type { HistogramData } from '@quanteon/core';

export interface ExceedanceChartProps {
  histogram: HistogramData;
  thresholds?: number[];
  confidenceLevel?: number;
  height?: number;
  className?: string;
  showUncertaintyBand?: boolean;
  varValue?: number;
  onThresholdChange?: (threshold: number, exceedanceProb: number) => void;
}

const DEFAULT_CONFIDENCE = 0.95;
const CHART_MARGIN = { top: 20, right: 40, bottom: 50, left: 70 };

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

interface ExceedancePoint {
  threshold: number;
  exceedanceProb: number;
  ciLower: number;
  ciUpper: number;
  count: number;
}

export function ExceedanceChart({
  histogram,
  thresholds = [],
  confidenceLevel = DEFAULT_CONFIDENCE,
  height = 300,
  className = '',
  showUncertaintyBand = true,
  varValue,
  onThresholdChange,
}: ExceedanceChartProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [hoveredPoint, setHoveredPoint] = useState<ExceedancePoint | null>(null);
  const [hoverPos, setHoverPos] = useState<{ x: number; y: number } | null>(null);

  const exceedanceData = useMemo((): ExceedancePoint[] => {
    const { bins, counts, binEdges, binWidth } = histogram;
    if (!bins.length || !counts.length || !binEdges.length) return [];

    const totalCount = counts.reduce((a, b) => a + b, 0);
    if (totalCount === 0) return [];

    const sortedThresholds = Array.from(new Set([
      ...binEdges,
      ...thresholds,
      varValue,
    ].filter((v): v is number => typeof v === 'number' && !isNaN(v)))).sort((a, b) => a - b);

    return sortedThresholds.map((threshold) => {
      const exceedCount = bins
        .filter((b, i) => b >= threshold)
        .reduce((sum, _, i) => sum + counts[bins.indexOf(bins.find((b2) => b2 >= threshold)!.toString() as any)], 0);

      let exceedCountCorrect = 0;
      for (let i = 0; i < bins.length; i++) {
        if (bins[i] >= threshold) {
          exceedCountCorrect += counts[i];
        }
      }

      const exceedanceProb = exceedCountCorrect / totalCount;
      const se = Math.sqrt((exceedanceProb * (1 - exceedanceProb)) / totalCount);
      const z = 1.96;
      const ciLower = Math.max(0, exceedanceProb - z * se);
      const ciUpper = Math.min(1, exceedanceProb + z * se);

      return {
        threshold,
        exceedanceProb,
        ciLower,
        ciUpper,
        count: exceedCountCorrect,
      };
    });
  }, [histogram, thresholds, varValue, confidenceLevel]);

  const drawChart = React.useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || !exceedanceData.length) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const rect = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    canvas.width = rect.width * dpr;
    canvas.height = rect.height * dpr;
    ctx.scale(dpr, dpr);

    const width = rect.width;
    const chartHeight = rect.height;
    const plotWidth = width - CHART_MARGIN.left - CHART_MARGIN.right;
    const plotHeight = chartHeight - CHART_MARGIN.top - CHART_MARGIN.bottom;

    ctx.clearRect(0, 0, width, chartHeight);

    const thresholds = exceedanceData.map((d) => d.threshold);
    const minThreshold = Math.min(...thresholds);
    const maxThreshold = Math.max(...thresholds);
    const thresholdRange = maxThreshold - minThreshold || 1;

    const xScale = (t: number) => CHART_MARGIN.left + ((t - minThreshold) / thresholdRange) * plotWidth;
    const yScale = (p: number) => CHART_MARGIN.top + plotHeight - p * plotHeight;

    const gridColor = 'var(--color-quanteon-border)';
    const textColor = 'var(--color-quanteon-text-secondary)';
    const primaryColor = 'var(--color-quanteon-primary)';
    const warningColor = 'var(--color-quanteon-warning)';
    const errorColor = 'var(--color-quanteon-error)';

    ctx.strokeStyle = gridColor;
    ctx.lineWidth = 1;
    ctx.font = '11px "JetBrains Mono", monospace';
    ctx.fillStyle = textColor;

    for (let i = 0; i <= 5; i++) {
      const y = CHART_MARGIN.top + (plotHeight * i) / 5;
      const prob = 1 - i / 5;
      ctx.beginPath();
      ctx.moveTo(CHART_MARGIN.left, y);
      ctx.lineTo(CHART_MARGIN.left + plotWidth, y);
      ctx.stroke();
      ctx.textAlign = 'right';
      ctx.fillText(formatPercent(prob, 0), CHART_MARGIN.left - 8, y + 4);
    }

    for (let i = 0; i <= 5; i++) {
      const x = CHART_MARGIN.left + (plotWidth * i) / 5;
      const thresh = minThreshold + (thresholdRange * i) / 5;
      ctx.beginPath();
      ctx.moveTo(x, CHART_MARGIN.top);
      ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
      ctx.stroke();
      ctx.textAlign = 'center';
      ctx.fillText(formatNumber(thresh, 1), x, CHART_MARGIN.top + plotHeight + 18);
    }

    ctx.beginPath();
    ctx.moveTo(CHART_MARGIN.left, CHART_MARGIN.top);
    ctx.lineTo(CHART_MARGIN.left, CHART_MARGIN.top + plotHeight);
    ctx.lineTo(CHART_MARGIN.left + plotWidth, CHART_MARGIN.top + plotHeight);
    ctx.stroke();

    if (showUncertaintyBand) {
      const bandPath = new Path2D();
      exceedanceData.forEach((point, i) => {
        const x = xScale(point.threshold);
        const yLower = yScale(point.ciUpper);
        const yUpper = yScale(point.ciLower);
        if (i === 0) {
          bandPath.moveTo(x, yLower);
        } else {
          bandPath.lineTo(x, yLower);
        }
      });
      for (let i = exceedanceData.length - 1; i >= 0; i--) {
        const point = exceedanceData[i];
        const x = xScale(point.threshold);
        const yUpper = yScale(point.ciLower);
        bandPath.lineTo(x, yUpper);
      }
      bandPath.closePath();

      const gradient = ctx.createLinearGradient(0, CHART_MARGIN.top, 0, CHART_MARGIN.top + plotHeight);
      gradient.addColorStop(0, 'rgba(108, 140, 255, 0.15)');
      gradient.addColorStop(1, 'rgba(108, 140, 255, 0.05)');
      ctx.fillStyle = gradient;
      ctx.fill(bandPath);
    }

    ctx.beginPath();
    exceedanceData.forEach((point, i) => {
      const x = xScale(point.threshold);
      const y = yScale(point.exceedanceProb);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = primaryColor;
    ctx.lineWidth = 2.5;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.stroke();

    exceedanceData.forEach((point) => {
      const x = xScale(point.threshold);
      const y = yScale(point.exceedanceProb);
      ctx.beginPath();
      ctx.arc(x, y, 4, 0, Math.PI * 2);
      ctx.fillStyle = primaryColor;
      ctx.fill();
      ctx.strokeStyle = 'var(--color-quanteon-bg)';
      ctx.lineWidth = 2;
      ctx.stroke();
    });

    if (varValue !== undefined) {
      const x = xScale(varValue);
      const varPoint = exceedanceData.find((p) => p.threshold === varValue) || exceedanceData.reduce((prev, curr) =>
        Math.abs(curr.threshold - varValue) < Math.abs(prev.threshold - varValue) ? curr : prev
      );
      const y = yScale(varPoint.exceedanceProb);

      ctx.beginPath();
      ctx.moveTo(x, CHART_MARGIN.top);
      ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
      ctx.strokeStyle = warningColor;
      ctx.lineWidth = 2;
      ctx.setLineDash([6, 4]);
      ctx.stroke();
      ctx.setLineDash([]);

      ctx.beginPath();
      ctx.arc(x, y, 6, 0, Math.PI * 2);
      ctx.fillStyle = warningColor;
      ctx.fill();
      ctx.strokeStyle = 'var(--color-quanteon-bg)';
      ctx.lineWidth = 2;
      ctx.stroke();

      ctx.fillStyle = warningColor;
      ctx.font = 'bold 11px "JetBrains Mono", monospace';
      ctx.textAlign = 'center';
      ctx.fillText(`VaR ${formatNumber(varValue)}`, x, CHART_MARGIN.top - 8);
      ctx.fillText(`P(X>${formatNumber(varValue)})=${formatPercent(varPoint.exceedanceProb)}`, x, CHART_MARGIN.top - 20);
    }

    if (hoveredPoint) {
      const x = xScale(hoveredPoint.threshold);
      const y = yScale(hoveredPoint.exceedanceProb);

      ctx.beginPath();
      ctx.arc(x, y, 8, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.6)';
      ctx.lineWidth = 2;
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(x, CHART_MARGIN.top);
      ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.3)';
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 4]);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    ctx.save();
    ctx.translate(20, CHART_MARGIN.top + plotHeight / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.fillStyle = textColor;
    ctx.font = '12px "Inter", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText('Exceedance Probability P(X > threshold)', 0, 0);
    ctx.restore();

    ctx.fillStyle = textColor;
    ctx.font = '12px "Inter", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText('Threshold', CHART_MARGIN.left + plotWidth / 2, CHART_MARGIN.top + plotHeight + 40);
  }, [exceedanceData, showUncertaintyBand, varValue, confidenceLevel, hoveredPoint]);

  useEffect(() => {
    drawChart();
    window.addEventListener('resize', drawChart);
    return () => window.removeEventListener('resize', drawChart);
  }, [drawChart]);

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!exceedanceData.length || !canvasRef.current) return;

    const rect = canvasRef.current.getBoundingClientRect();
    const mouseX = e.clientX - rect.left;
    const mouseY = e.clientY - rect.top;

    const plotWidth = rect.width - CHART_MARGIN.left - CHART_MARGIN.right;
    const thresholds = exceedanceData.map((d) => d.threshold);
    const minThreshold = Math.min(...thresholds);
    const maxThreshold = Math.max(...thresholds);
    const thresholdRange = maxThreshold - minThreshold || 1;

    const thresholdValue = minThreshold + ((mouseX - CHART_MARGIN.left) / plotWidth) * thresholdRange;

    let closestPoint = exceedanceData.reduce((prev, curr) =>
      Math.abs(curr.threshold - thresholdValue) < Math.abs(prev.threshold - thresholdValue) ? curr : prev
    );

    const x = CHART_MARGIN.left + ((closestPoint.threshold - minThreshold) / thresholdRange) * plotWidth;
    if (Math.abs(mouseX - x) < 20) {
      setHoveredPoint(closestPoint);
      setHoverPos({ x: mouseX, y: mouseY });
      onThresholdChange?.(closestPoint.threshold, closestPoint.exceedanceProb);
    } else {
      setHoveredPoint(null);
      setHoverPos(null);
    }
  };

  const handleMouseLeave = () => {
    setHoveredPoint(null);
    setHoverPos(null);
  };

  if (!exceedanceData.length) {
    return (
      <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-8 text-center ${className}`} style={{ height }}>
        <p className="text-quanteon-text-secondary">No data to display</p>
      </div>
    );
  }

  const varPoint = varValue !== undefined
    ? exceedanceData.find((p) => p.threshold === varValue) ||
      exceedanceData.reduce((prev, curr) =>
        Math.abs(curr.threshold - varValue) < Math.abs(prev.threshold - varValue) ? curr : prev
      )
    : null;

  return (
    <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-4 ${className}`} style={{ height: height + 60 }}>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-quanteon-text-primary font-semibold">Exceedance Probability</h3>
        <div className="flex items-center gap-4 text-xs text-quanteon-text-secondary">
          {showUncertaintyBand && (
            <span className="flex items-center gap-1">
              <span className="w-3 h-3 rounded bg-quanteon-primary/20 border border-quanteon-primary/30"></span> {Math.round(confidenceLevel * 100)}% CI
            </span>
          )}
          {varValue !== undefined && (
            <span className="flex items-center gap-1">
              <span className="w-3 h-3 rounded bg-quanteon-warning/20 border border-quanteon-warning/30"></span> VaR
            </span>
          )}
        </div>
      </div>

      <div className="relative" style={{ height }}>
        <canvas
          ref={canvasRef}
          width={800}
          height={height}
          style={{ width: '100%', height: '100%', display: 'block', cursor: 'crosshair' }}
          onMouseMove={handleMouseMove}
          onMouseLeave={handleMouseLeave}
          aria-label="Exceedance probability curve with uncertainty band"
          role="img"
        />
        {hoveredPoint && hoverPos && (
          <div
            className="absolute pointer-events-none z-10 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 text-xs font-mono text-quanteon-text-primary shadow-lg"
            style={{
              left: hoverPos.x + 12,
              top: hoverPos.y - 80,
            }}
          >
            <div className="text-quanteon-primary font-semibold mb-1">Threshold: {formatNumber(hoveredPoint.threshold)}</div>
            <div>{`P(X > threshold): `}<span className="text-quanteon-warning">{formatPercent(hoveredPoint.exceedanceProb)}</span></div>
            <div>95% CI: [{formatPercent(hoveredPoint.ciLower)}, {formatPercent(hoveredPoint.ciUpper)}]</div>
            <div>Exceeding samples: {hoveredPoint.count.toLocaleString()}</div>
          </div>
        )}
      </div>

      <div className="mt-4 grid grid-cols-2 sm:grid-cols-4 gap-4 text-xs">
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">At VaR</div>
          <div className="text-quanteon-warning font-mono">
            {varPoint ? formatPercent(varPoint.exceedanceProb) : '—'}
          </div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">At 99%ile</div>
          <div className="text-quanteon-error font-mono">
            {(() => {
              const p99 = exceedanceData.find((p) => p.threshold >= exceedanceData[Math.floor(exceedanceData.length * 0.99)]?.threshold);
              return p99 ? formatPercent(p99.exceedanceProb) : '—';
            })()}
          </div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">Min Threshold</div>
          <div className="text-quanteon-text-primary font-mono">{formatNumber(exceedanceData[0].threshold)}</div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">Max Threshold</div>
          <div className="text-quanteon-text-primary font-mono">{formatNumber(exceedanceData[exceedanceData.length - 1].threshold)}</div>
        </div>
      </div>

      <div className="mt-4 p-3 bg-quanteon-bg-secondary rounded-lg border border-quanteon-border/50">
        <p className="text-quanteon-text-secondary text-sm leading-relaxed">
          <strong className="text-quanteon-text-primary">Interpretation:</strong> The curve shows the probability that losses exceed a given threshold.
          {varValue !== undefined && ` At the VaR level (${formatNumber(varValue)}), the exceedance probability is ${varPoint ? formatPercent(varPoint.exceedanceProb) : '—'}.`}
          The shaded band represents the {Math.round(confidenceLevel * 100)}% confidence interval around the estimate.
          Steeper curves indicate heavier tail risk.
        </p>
      </div>
    </div>
  );
}

export default ExceedanceChart;