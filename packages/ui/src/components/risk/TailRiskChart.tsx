import React, { useMemo, useRef, useEffect } from 'react';
import type { HistogramData, TailRiskMetrics } from '@quanteon/core';

export interface TailRiskChartProps {
  histogram: HistogramData;
  tailMetrics?: TailRiskMetrics;
  varValue?: number;
  cvarValue?: number;
  confidenceLevel?: number;
  height?: number;
  className?: string;
  showQuantileMarkers?: boolean;
  highlightTail?: boolean;
}

const DEFAULT_CONFIDENCE = 0.95;
const CHART_MARGIN = { top: 20, right: 40, bottom: 50, left: 60 };

function formatNumber(value: number, decimals = 2): string {
  if (Math.abs(value) >= 1000) {
    return value.toLocaleString(undefined, { minimumFractionDigits: decimals, maximumFractionDigits: decimals });
  }
  if (Math.abs(value) >= 1) {
    return value.toFixed(decimals);
  }
  if (value === 0) return '0';
  return value.toExponential(2);
}

function getQuantileColor(quantile: number): string {
  if (quantile >= 0.99) return 'var(--color-quanteon-error)';
  if (quantile >= 0.95) return 'var(--color-quanteon-warning)';
  if (quantile >= 0.90) return 'var(--color-quanteon-primary)';
  return 'var(--color-quanteon-secondary)';
}

export function TailRiskChart({
  histogram,
  tailMetrics,
  varValue,
  cvarValue,
  confidenceLevel = DEFAULT_CONFIDENCE,
  height = 300,
  className = '',
  showQuantileMarkers = true,
  highlightTail = true,
}: TailRiskChartProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const tooltipRef = useRef<HTMLDivElement>(null);
  const [hoveredBin, setHoveredBin] = React.useState<{ index: number; x: number; y: number } | null>(null);

  const chartData = useMemo(() => {
    const { bins, counts, binEdges, density } = histogram;
    if (!bins.length || !counts.length || !binEdges.length) return null;

    const maxCount = Math.max(...counts);
    const maxDensity = Math.max(...density);
    const totalCount = counts.reduce((a, b) => a + b, 0);

    const binData = bins.map((binCenter, i) => ({
      x: binCenter,
      count: counts[i],
      density: density[i],
      leftEdge: binEdges[i],
      rightEdge: binEdges[i + 1],
      width: binEdges[i + 1] - binEdges[i],
      cumulativeProb: counts.slice(0, i + 1).reduce((a, b) => a + b, 0) / totalCount,
    }));

    const varThreshold = varValue ?? (tailMetrics?.quantile95 ?? binData[Math.floor(binData.length * confidenceLevel)]?.x);
    const tailStartIndex = binData.findIndex((b) => b.rightEdge >= varThreshold);

    return {
      bins: binData,
      maxCount,
      maxDensity,
      totalCount,
      varThreshold,
      tailStartIndex: tailStartIndex >= 0 ? tailStartIndex : Math.floor(binData.length * confidenceLevel),
    };
  }, [histogram, tailMetrics, varValue, confidenceLevel]);

  const drawChart = React.useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || !chartData) return;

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

    const xScale = (x: number) => CHART_MARGIN.left + ((x - chartData.bins[0].leftEdge) / (chartData.bins[chartData.bins.length - 1].rightEdge - chartData.bins[0].leftEdge)) * plotWidth;
    const yScale = (count: number) => CHART_MARGIN.top + plotHeight - (count / chartData.maxCount) * plotHeight;

    const gradient = ctx.createLinearGradient(0, CHART_MARGIN.top, 0, CHART_MARGIN.top + plotHeight);
    gradient.addColorStop(0, 'rgba(108, 140, 255, 0.4)');
    gradient.addColorStop(1, 'rgba(108, 140, 255, 0.05)');

    const tailGradient = ctx.createLinearGradient(0, CHART_MARGIN.top, 0, CHART_MARGIN.top + plotHeight);
    tailGradient.addColorStop(0, 'rgba(241, 108, 121, 0.5)');
    tailGradient.addColorStop(1, 'rgba(241, 108, 121, 0.1)');

    chartData.bins.forEach((bin, i) => {
      const x = xScale(bin.leftEdge);
      const barWidth = Math.max(1, xScale(bin.rightEdge) - xScale(bin.leftEdge));
      const barHeight = plotHeight - (plotHeight - (yScale(bin.count) - CHART_MARGIN.top));
      const y = yScale(bin.count);

      const isTail = highlightTail && i >= chartData.tailStartIndex;

      ctx.fillStyle = isTail ? tailGradient : gradient;
      ctx.fillRect(x, y, barWidth, plotHeight - (y - CHART_MARGIN.top));

      ctx.strokeStyle = isTail ? 'rgba(241, 108, 121, 0.8)' : 'rgba(108, 140, 255, 0.6)';
      ctx.lineWidth = 1;
      ctx.strokeRect(x, y, barWidth, plotHeight - (y - CHART_MARGIN.top));
    });

    if (hoveredBin && hoveredBin.index < chartData.bins.length) {
      const bin = chartData.bins[hoveredBin.index];
      const x = xScale(bin.leftEdge);
      const barWidth = Math.max(1, xScale(bin.rightEdge) - xScale(bin.leftEdge));
      const y = yScale(bin.count);

      ctx.fillStyle = 'rgba(255, 255, 255, 0.15)';
      ctx.fillRect(x, y, barWidth, plotHeight - (y - CHART_MARGIN.top));
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.5)';
      ctx.lineWidth = 2;
      ctx.strokeRect(x, y, barWidth, plotHeight - (y - CHART_MARGIN.top));
    }

    if (showQuantileMarkers) {
      const quantiles = [
        { q: 0.90, label: '90%', color: getQuantileColor(0.90) },
        { q: 0.95, label: '95%', color: getQuantileColor(0.95) },
        { q: 0.99, label: '99%', color: getQuantileColor(0.99) },
      ];

      quantiles.forEach(({ q, label, color }) => {
        const targetProb = q;
        let quantileValue = chartData.bins[Math.floor(chartData.bins.length * targetProb)]?.x;
        if (tailMetrics) {
          if (q === 0.95) quantileValue = tailMetrics.quantile95;
          else if (q === 0.99) quantileValue = tailMetrics.quantile99;
          else if (q === 0.995) quantileValue = tailMetrics.quantile995;
        }
        if (quantileValue === undefined) return;

        const x = xScale(quantileValue);
        ctx.beginPath();
        ctx.moveTo(x, CHART_MARGIN.top);
        ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
        ctx.strokeStyle = color;
        ctx.lineWidth = 2;
        ctx.setLineDash([6, 4]);
        ctx.stroke();
        ctx.setLineDash([]);

        ctx.fillStyle = color;
        ctx.font = '11px "JetBrains Mono", monospace';
        ctx.textAlign = 'center';
        ctx.fillText(label, x, CHART_MARGIN.top - 4);
      });
    }

    if (varValue !== undefined) {
      const x = xScale(varValue);
      ctx.beginPath();
      ctx.moveTo(x, CHART_MARGIN.top);
      ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
      ctx.strokeStyle = 'var(--color-quanteon-warning)';
      ctx.lineWidth = 2.5;
      ctx.setLineDash([4, 4]);
      ctx.stroke();
      ctx.setLineDash([]);

      ctx.fillStyle = 'var(--color-quanteon-warning)';
      ctx.font = 'bold 11px "JetBrains Mono", monospace';
      ctx.textAlign = 'center';
      ctx.fillText(`VaR ${formatNumber(varValue)}`, x, CHART_MARGIN.top - 18);
    }

    if (cvarValue !== undefined) {
      const x = xScale(cvarValue);
      ctx.beginPath();
      ctx.moveTo(x, CHART_MARGIN.top);
      ctx.lineTo(x, CHART_MARGIN.top + plotHeight);
      ctx.strokeStyle = 'var(--color-quanteon-error)';
      ctx.lineWidth = 2.5;
      ctx.setLineDash([8, 4]);
      ctx.stroke();
      ctx.setLineDash([]);

      ctx.fillStyle = 'var(--color-quanteon-error)';
      ctx.font = 'bold 11px "JetBrains Mono", monospace';
      ctx.textAlign = 'center';
      ctx.fillText(`CVaR ${formatNumber(cvarValue)}`, x, CHART_MARGIN.top - 32);
    }

    ctx.strokeStyle = 'var(--color-quanteon-border)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(CHART_MARGIN.left, CHART_MARGIN.top);
    ctx.lineTo(CHART_MARGIN.left, CHART_MARGIN.top + plotHeight);
    ctx.lineTo(CHART_MARGIN.left + plotWidth, CHART_MARGIN.top + plotHeight);
    ctx.stroke();

    ctx.fillStyle = 'var(--color-quanteon-text-secondary)';
    ctx.font = '11px "JetBrains Mono", monospace';
    ctx.textAlign = 'center';

    const xTicks = 5;
    for (let i = 0; i <= xTicks; i++) {
      const x = CHART_MARGIN.left + (plotWidth * i) / xTicks;
      const val = chartData.bins[0].leftEdge + (chartData.bins[chartData.bins.length - 1].rightEdge - chartData.bins[0].leftEdge) * (i / xTicks);
      ctx.fillText(formatNumber(val, 1), x, CHART_MARGIN.top + plotHeight + 18);
    }

    ctx.textAlign = 'right';
    ctx.save();
    ctx.translate(15, CHART_MARGIN.top + plotHeight / 2);
    ctx.rotate(-Math.PI / 2);
    ctx.fillText('Frequency', 0, 0);
    ctx.restore();
  }, [chartData, highlightTail, showQuantileMarkers, varValue, cvarValue, tailMetrics]);

  useEffect(() => {
    drawChart();
    window.addEventListener('resize', drawChart);
    return () => window.removeEventListener('resize', drawChart);
  }, [drawChart]);

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!chartData || !canvasRef.current) return;

    const rect = canvasRef.current.getBoundingClientRect();
    const mouseX = e.clientX - rect.left;
    const mouseY = e.clientY - rect.top;

    const plotWidth = rect.width - CHART_MARGIN.left - CHART_MARGIN.right;
    const xValue = chartData.bins[0].leftEdge + (chartData.bins[chartData.bins.length - 1].rightEdge - chartData.bins[0].leftEdge) * ((mouseX - CHART_MARGIN.left) / plotWidth);

    const binIndex = chartData.bins.findIndex((b) => xValue >= b.leftEdge && xValue < b.rightEdge);
    if (binIndex >= 0) {
      setHoveredBin({ index: binIndex, x: mouseX, y: mouseY });
    } else {
      setHoveredBin(null);
    }
  };

  const handleMouseLeave = () => {
    setHoveredBin(null);
  };

  if (!chartData) {
    return (
      <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-8 text-center ${className}`} style={{ height }}>
        <p className="text-quanteon-text-secondary">No data to display</p>
      </div>
    );
  }

  const tailPercentage = ((chartData.bins.length - chartData.tailStartIndex) / chartData.bins.length * 100).toFixed(1);

  return (
    <div className={`bg-quanteon-bg-elevated border border-quanteon-border rounded-xl p-4 ${className}`} style={{ height: height + 60 }}>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-quanteon-text-primary font-semibold">Tail Risk Distribution</h3>
        <div className="flex items-center gap-4 text-xs text-quanteon-text-secondary">
          <span className="flex items-center gap-1">
            <span className="w-3 h-3 rounded bg-quanteon-primary/30 border border-quanteon-primary"></span> Body
          </span>
          {highlightTail && (
            <span className="flex items-center gap-1">
              <span className="w-3 h-3 rounded bg-quanteon-error/30 border border-quanteon-error"></span> Tail ({tailPercentage}%)
            </span>
          )}
        </div>
      </div>

      <div className="relative" style={{ height }}>
        <canvas
          ref={canvasRef}
          width={800}
          height={height}
          style={{ width: '100%', height: '100%', display: 'block' }}
          onMouseMove={handleMouseMove}
          onMouseLeave={handleMouseLeave}
          aria-label="Tail risk histogram with quantile markers"
          role="img"
        />
        {hoveredBin && chartData.bins[hoveredBin.index] && (
          <div
            ref={tooltipRef}
            className="absolute pointer-events-none z-10 bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 text-xs font-mono text-quanteon-text-primary shadow-lg"
            style={{
              left: hoveredBin.x + 10,
              top: hoveredBin.y - 60,
              transform: 'translateX(0)',
            }}
          >
            <div>Range: [{formatNumber(chartData.bins[hoveredBin.index].leftEdge)}, {formatNumber(chartData.bins[hoveredBin.index].rightEdge)}]</div>
            <div>Count: {chartData.bins[hoveredBin.index].count.toLocaleString()}</div>
            <div>Density: {formatNumber(chartData.bins[hoveredBin.index].density, 4)}</div>
            <div>Cum. Prob: {(chartData.bins[hoveredBin.index].cumulativeProb * 100).toFixed(1)}%</div>
          </div>
        )}
      </div>

      <div className="mt-4 grid grid-cols-2 sm:grid-cols-4 gap-4 text-xs">
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">Total Samples</div>
          <div className="text-quanteon-text-primary font-mono">{chartData.totalCount.toLocaleString()}</div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">VaR Threshold</div>
          <div className="text-quanteon-warning font-mono">{formatNumber(chartData.varThreshold)}</div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">Tail Bins</div>
          <div className="text-quanteon-error font-mono">{chartData.bins.length - chartData.tailStartIndex}</div>
        </div>
        <div className="bg-quanteon-bg-secondary rounded-lg p-3 border border-quanteon-border/50">
          <div className="text-quanteon-text-secondary">Tail Mass</div>
          <div className="text-quanteon-text-primary font-mono">
            {(chartData.bins.slice(chartData.tailStartIndex).reduce((a, b) => a + b.count, 0) / chartData.totalCount * 100).toFixed(2)}%
          </div>
        </div>
      </div>
    </div>
  );
}

export default TailRiskChart;