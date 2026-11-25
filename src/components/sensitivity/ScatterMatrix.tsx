/**
 * ScatterMatrix - Pairwise scatter plots with marginal distributions
 * Features: scatter plots, histograms on diagonal, correlation values, brushing, export
 */

import {
  ResponsiveContainer,
  ScatterChart,
  Scatter,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
  Cell,
  Area,
} from 'recharts';
import { useMemo, useRef, useCallback, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  SampleMatrix,
  QUANTEON_COLORS,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  BaseChartProps,
  getSeriesColor,
  calculateMean,
  calculateStdDev,
  calculatePercentile,
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';

export interface ScatterMatrixData {
  variables: string[];
  samples: number[][]; // [n_samples, n_variables]
  variableLabels?: Record<string, string>;
  correlations?: number[][];
}

interface ScatterMatrixProps extends BaseChartProps {
  data: ScatterMatrixData;
  showDiagonalHistograms?: boolean;
  showCorrelation?: boolean;
  pointSize?: number;
  opacity?: number;
  animationDuration?: number;
  selectedIndices?: number[];
  onSelectionChange?: (indices: number[]) => void;
}

const histogramBins = 20;

export const ScatterMatrix: React.FC<ScatterMatrixProps> = ({
  data,
  showDiagonalHistograms = true,
  showCorrelation = true,
  pointSize = 3,
  opacity = 0.5,
  width,
  height = 500,
  margin,
  showGrid = true,
  showLegend = false,
  animationDuration = 300,
  className,
  'aria-label': ariaLabel = 'Scatter plot matrix',
  'aria-describedby': ariaDescribedBy,
  onExport,
  selectedIndices = [],
  onSelectionChange,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [hoveredCell, setHoveredCell] = useState<{ row: number; col: number } | null>(null);
  const [brushExtent, setBrushExtent] = useState<{ x: [number, number]; y: [number, number] } | null>(null);

  const nVars = data.variables.length;
  const chartWidth = width ?? containerWidth ?? config.width;
  const cellSize = (chartWidth - config.margin.left - config.margin.right) / nVars;
  const cellHeight = cellSize;

  // Prepare data for each cell
  const cellData = useMemo(() => {
    const { variables, samples, correlations, variableLabels } = data;
    const result: Array<{
      row: number;
      col: number;
      variableRow: string;
      variableCol: string;
      labelRow: string;
      labelCol: string;
      points: Array<{ x: number; y: number; index: number; selected: boolean }>;
      xMin: number;
      xMax: number;
      yMin: number;
      yMax: number;
      correlation?: number;
      histogramData?: Array<{ x: number; y: number }>;
      isDiagonal: boolean;
      isHovered: boolean;
    }> = [];

    for (let i = 0; i < nVars; i++) {
      const colData = samples.map((row, idx) => row[i]);
      const xMin = Math.min(...colData);
      const xMax = Math.max(...colData);
      const xMean = calculateMean(colData);
      const xStd = calculateStdDev(colData, xMean);

      for (let j = 0; j < nVars; j++) {
        const rowData = samples.map((row, idx) => row[j]);
        const yMin = Math.min(...rowData);
        const yMax = Math.max(...rowData);

        const points = samples.map((row, idx) => ({
          x: row[i],
          y: row[j],
          index: idx,
          selected: selectedIndices.includes(idx),
        }));

        let histogramData: Array<{ x: number; y: number }> | undefined;
        if (i === j && showDiagonalHistograms) {
          // Create histogram for diagonal
          const binWidth = (xMax - xMin) / histogramBins;
          const bins = new Array(histogramBins).fill(0);
          colData.forEach((val) => {
            const binIdx = Math.min(Math.floor((val - xMin) / binWidth), histogramBins - 1);
            bins[binIdx]++;
          });
          const maxCount = Math.max(...bins);
          histogramData = bins.map((count, k) => ({
            x: xMin + (k + 0.5) * binWidth,
            y: maxCount > 0 ? count / maxCount : 0,
          }));
        }

        result.push({
          row: i,
          col: j,
          variableRow: variables[i],
          variableCol: variables[j],
          labelRow: variableLabels?.[variables[i]] ?? variables[i],
          labelCol: variableLabels?.[variables[j]] ?? variables[j],
          points,
          xMin,
          xMax,
          yMin,
          yMax,
          correlation: correlations?.[i]?.[j],
          histogramData,
          isDiagonal: i === j,
          isHovered: hoveredCell?.row === i && hoveredCell?.col === j,
        });
      }
    }
    return result;
  }, [data, nVars, showDiagonalHistograms, hoveredCell, selectedIndices]);

  const handleExport = useCallback(
    (format: 'png' | 'svg') => {
      if (svgRef.current) {
        onExport?.(format);
      }
    },
    [onExport]
  );

  // Custom tooltip for scatter cells
  const ScatterTooltip = useCallback(
    ({ active, payload }: { active?: boolean; payload?: Array<{ value: number; payload: { x: number; y: number; index: number } }> }) => {
      if (!active || !payload || !payload[0]) return null;
      const item = payload[0].payload;
      const cell = cellData.find(
        (c) => c.row === hoveredCell?.row && c.col === hoveredCell?.col
      );
      if (!cell) return null;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            'bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg',
            'min-w-[200px]'
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm font-semibold mb-2">
            {cell.labelCol} vs {cell.labelRow}
          </p>
          <div className="space-y-1 text-sm">
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">{cell.labelCol}:</span>
              <span className="text-quanteon-text-primary font-mono">{defaultFormatter(item.x)}</span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">{cell.labelRow}:</span>
              <span className="text-quanteon-text-primary font-mono">{defaultFormatter(item.y)}</span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">Sample:</span>
              <span className="text-quanteon-text-primary font-mono">#{item.index}</span>
            </p>
            {cell.correlation !== undefined && (
              <p className="flex justify-between border-t border-quanteon-border/30 pt-1 mt-1 font-semibold">
                <span className="text-quanteon-text-secondary">Correlation:</span>
                <span className={clsx(
                  'font-mono',
                  cell.correlation! > 0 ? 'text-quanteon-secondary' :
                  cell.correlation! < 0 ? 'text-quanteon-error' : 'text-quanteon-text-muted'
                )}>
                  {defaultFormatter(cell.correlation!)}
                </span>
              </p>
            )}
          </div>
        </motion.div>
      );
    },
    [cellData, hoveredCell]
  );

  const description = useMemo(
    () =>
      createChartDescription(
        'Scatter plot matrix',
        nVars * nVars,
        `Pairwise scatter plots for ${nVars} variables with ${showDiagonalHistograms ? 'marginal histograms' : 'correlation values'} on diagonal.`
      ),
    [nVars, showDiagonalHistograms]
  );

  const renderCell = (cell: typeof cellData[0], index: number) => {
    const x = config.margin.left + cell.col * cellSize;
    const y = config.margin.top + cell.row * cellHeight;

    if (cell.isDiagonal && showDiagonalHistograms && cell.histogramData) {
      // Diagonal: Histogram / Density
      return (
        <g key={`diag-${index}`} transform={`translate(${x}, ${y})`}>
          <defs>
            <linearGradient id={`diag-grad-${index}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={QUANTEON_COLORS.primary} stopOpacity={0.7} />
              <stop offset="100%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.3} />
            </linearGradient>
          </defs>
          <Area
            data={cell.histogramData}
            type="monotone"
            dataKey="y"
            xKey="x"
            stroke="none"
            fill="url(#diag-grad-{index})"
            fillOpacity={0.6}
            height={cellHeight - config.margin.top - config.margin.bottom}
            width={cellSize - config.margin.left - config.margin.right}
          />
          {showCorrelation && cell.correlation !== undefined && (
            <text
              x={cellSize / 2 - config.margin.left / 2}
              y={cellHeight / 2 - config.margin.top / 2 + 4}
              fill={QUANTEON_COLORS.textMuted}
              fontSize={Math.max(10, cellSize * 0.15)}
              fontFamily="var(--font-mono)"
              fontWeight={600}
              textAnchor="middle"
              dominantBaseline="middle"
            >
              {cell.correlation.toFixed(2)}
            </text>
          )}
        </g>
      );
    }

    // Off-diagonal: Scatter plot
    const xDomain = [cell.xMin - (cell.xMax - cell.xMin) * 0.05, cell.xMax + (cell.xMax - cell.xMin) * 0.05];
    const yDomain = [cell.yMin - (cell.yMax - cell.yMin) * 0.05, cell.yMax + (cell.yMax - cell.yMin) * 0.05];

    return (
      <g key={`scatter-${index}`} transform={`translate(${x}, ${y})`}>
        <CartesianGrid
          strokeDasharray="2 2"
          stroke={QUANTEON_COLORS.border}
          vertical={showGrid}
          horizontal={showGrid}
          width={cellSize - config.margin.left - config.margin.right}
          height={cellHeight - config.margin.top - config.margin.bottom}
        />
        <XAxis
          type="number"
          domain={xDomain}
          tickFormatter={defaultFormatter}
          tick={{ fill: QUANTEON_COLORS.textMuted, fontSize: 8, fontFamily: 'var(--font-mono)' }}
          axisLine={{ stroke: QUANTEON_COLORS.border }}
          tickLine={{ stroke: QUANTEON_COLORS.border }}
          width={cellSize - config.margin.left - config.margin.right}
          height={cellHeight - config.margin.top - config.margin.bottom}
          hide={cell.row !== nVars - 1}
        />
        <YAxis
          type="number"
          domain={yDomain}
          tickFormatter={defaultFormatter}
          tick={{ fill: QUANTEON_COLORS.textMuted, fontSize: 8, fontFamily: 'var(--font-mono)' }}
          axisLine={{ stroke: QUANTEON_COLORS.border }}
          tickLine={{ stroke: QUANTEON_COLORS.border }}
          width={cellSize - config.margin.left - config.margin.right}
          height={cellHeight - config.margin.top - config.margin.bottom}
          hide={cell.col !== 0}
          orientation="left"
        />
        <Tooltip content={<ScatterTooltip />} wrapperStyle={{ pointerEvents: 'none' }} />

        <Scatter
          data={cell.points}
          name={`${cell.labelCol} vs ${cell.labelRow}`}
          fill={cell.isHovered ? QUANTEON_COLORS.highlight : QUANTEON_COLORS.primary}
          stroke={cell.isHovered ? QUANTEON_COLORS.highlightLight : QUANTEON_COLORS.primaryLight}
          strokeWidth={1}
          shape="circle"
          size={pointSize}
          opacity={opacity}
        >
          {cell.points.map((point, idx) => (
            <Cell
              key={`pt-${cell.row}-${cell.col}-${idx}`}
              fill={point.selected ? QUANTEON_COLORS.warning : (cell.isHovered ? QUANTEON_COLORS.highlight : QUANTEON_COLORS.primary)}
              stroke={point.selected ? QUANTEON_COLORS.warningLight : (cell.isHovered ? QUANTEON_COLORS.highlightLight : QUANTEON_COLORS.primaryLight)}
              strokeWidth={point.selected ? 2 : 1}
              size={point.selected ? pointSize * 1.5 : pointSize}
            />
          ))}
        </Scatter>

        {showCorrelation && cell.correlation !== undefined && !cell.isDiagonal && (
          <text
            x={cellSize / 2 - config.margin.left / 2 - 10}
            y={cellHeight / 2 - config.margin.top / 2 - 10}
            fill={
              cell.correlation > 0 ? QUANTEON_COLORS.secondary :
              cell.correlation < 0 ? QUANTEON_COLORS.error : QUANTEON_COLORS.textMuted
            }
            fontSize={Math.max(10, cellSize * 0.12)}
            fontFamily="var(--font-mono)"
            fontWeight={600}
            textAnchor="end"
            dominantBaseline="end"
          >
            r = {cell.correlation.toFixed(2)}
          </text>
        )}

        {/* Hover highlight */}
        {cell.isHovered && (
          <rect
            x={0}
            y={0}
            width={cellSize - config.margin.left - config.margin.right}
            height={cellHeight - config.margin.top - config.margin.bottom}
            fill="none"
            stroke={QUANTEON_COLORS.highlight}
            strokeWidth={2}
            strokeDasharray="4 4"
          />
        )}
      </g>
    );
  };

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx('w-full', className)}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, 'scatter-matrix')}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Scatter Matrix</h3>
          <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showDiagonalHistograms}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Histograms
            </label>
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showCorrelation}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Correlations
            </label>
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="scatter-matrix" />
      </div>

      <div className="relative" style={{ width: chartWidth, height: cellHeight * nVars + config.margin.top + config.margin.bottom }}>
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            {/* Row labels (Y-axis variables) */}
            <g>
              {data.variables.map((v, i) => (
                <text
                  key={`ylabel-${i}`}
                  x={config.margin.left - 12}
                  y={config.margin.top + i * cellHeight + cellHeight / 2 + 4}
                  fill={QUANTEON_COLORS.textSecondary}
                  fontSize={11}
                  fontFamily="var(--font-mono)"
                  textAnchor="end"
                  dominantBaseline="middle"
                  onMouseEnter={() => setHoveredCell({ row: i, col: 0 })}
                  onMouseLeave={() => setHoveredCell(null)}
                  style={{ cursor: 'default' }}
                >
                  {data.variableLabels?.[v] ?? v}
                </text>
              ))}
            </g>

            {/* Column labels (X-axis variables) - top */}
            <g>
              {data.variables.map((v, i) => (
                <text
                  key={`xlabel-${i}`}
                  x={config.margin.left + i * cellSize + cellSize / 2}
                  y={config.margin.top - 8}
                  fill={QUANTEON_COLORS.textSecondary}
                  fontSize={11}
                  fontFamily="var(--font-mono)"
                  textAnchor="middle"
                  dominantBaseline="bottom"
                  transform={`rotate(-45, ${config.margin.left + i * cellSize + cellSize / 2}, ${config.margin.top - 8})`}
                  onMouseEnter={() => setHoveredCell({ row: 0, col: i })}
                  onMouseLeave={() => setHoveredCell(null)}
                  style={{ cursor: 'default' }}
                >
                  {data.variableLabels?.[v] ?? v}
                </text>
              ))}
            </g>

            {/* Cells */}
            <g>
              {cellData.map((cell, idx) => renderCell(cell, idx))}
            </g>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Selection info */}
      {selectedIndices.length > 0 && (
        <div className="mt-3 flex items-center gap-3 text-sm">
          <span className="text-quanteon-text-secondary">
            {selectedIndices.length} point{selectedIndices.length !== 1 ? 's' : ''} selected
          </span>
          <button
            type="button"
            onClick={() => onSelectionChange?.([])}
            className="px-3 py-1.5 text-sm font-medium text-quanteon-text-secondary hover:text-quanteon-error transition-colors"
          >
            Clear Selection
          </button>
        </div>
      )}
    </motion.div>
  );
};

export default ScatterMatrix;