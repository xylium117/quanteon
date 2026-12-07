/**
 * CorrelationHeatmap - Matrix visualization with color scale and clustering
 * Features: diverging color scale, hierarchical clustering, tooltips, export
 */

import {
  ResponsiveContainer,
  XAxis,
  YAxis,
  Tooltip,
  Cell,
} from 'recharts';
import { useMemo, useRef, useCallback, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  QUANTEON_COLORS,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  useKeyboardNavigation,
  BaseChartProps,
  getDivergingColor,
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';

export interface CorrelationMatrix {
  variables: string[];
  matrix: number[][];
  clusters?: number[]; // cluster assignment for each variable
  variableLabels?: Record<string, string>;
}

export interface CorrelationHeatmapProps extends BaseChartProps {
  data: CorrelationMatrix;
  showValues?: boolean;
  cluster?: boolean;
  colorScale?: 'diverging' | 'sequential';
  minValue?: number;
  maxValue?: number;
  animationDuration?: number;
}

export const CorrelationHeatmap: React.FC<CorrelationHeatmapProps> = ({
  data,
  showValues = true,
  cluster = false,
  colorScale = 'diverging',
  minValue = -1,
  maxValue = 1,
  width,
  height = 400,
  margin,
  showGrid = false,
  showLegend = true,
  animationDuration = 500,
  className,
  'aria-label': ariaLabel = 'Correlation heatmap',
  'aria-describedby': ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedCell, setFocusedCell] = useState<{ row: number; col: number } | null>(null);
  const [sortOrder, setSortOrder] = useState<'original' | 'cluster' | 'alphabetical'>('original');

  // Prepare cell data
  const cells = useMemo(() => {
    const { variables, matrix, clusters, variableLabels } = data;
    const n = variables.length;
    const result: Array<{
      row: number;
      col: number;
      variableRow: string;
      variableCol: string;
      labelRow: string;
      labelCol: string;
      value: number;
      cluster?: number;
      isFocused: boolean;
      isDiagonal: boolean;
    }> = [];

    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        result.push({
          row: i,
          col: j,
          variableRow: variables[i],
          variableCol: variables[j],
          labelRow: variableLabels?.[variables[i]] ?? variables[i],
          labelCol: variableLabels?.[variables[j]] ?? variables[j],
          value: matrix[i]?.[j] ?? 0,
          cluster: clusters?.[i],
          isFocused: focusedCell?.row === i && focusedCell?.col === j,
          isDiagonal: i === j,
        });
      }
    }
    return result;
  }, [data, focusedCell]);

  // Keyboard navigation for cells
  const totalCells = data.variables.length * data.variables.length;
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: totalCells,
    currentIndex: focusedCell ? focusedCell.row * data.variables.length + focusedCell.col : -1,
    onIndexChange: (idx) => {
      const row = Math.floor(idx / data.variables.length);
      const col = idx % data.variables.length;
      setFocusedCell({ row, col });
    },
  });

  const handleExport = useCallback(
    (format: 'png' | 'svg') => {
      if (svgRef.current) {
        onExport?.(format);
      }
    },
    [onExport]
  );

  // Custom tooltip
  const CustomTooltip = useCallback(
    ({ active, payload }: { active?: boolean; payload?: Array<{ value: number; payload: typeof cells[0] }> }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      if (!item) return null;

      const strength = Math.abs(item.value) >= 0.7 ? 'Strong' : Math.abs(item.value) >= 0.4 ? 'Moderate' : 'Weak';
      const direction = item.value > 0 ? 'Positive' : item.value < 0 ? 'Negative' : 'None';

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            'bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg',
            'min-w-[240px]'
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm font-semibold mb-2">
            {item.labelRow} × {item.labelCol}
          </p>
          <div className="space-y-1.5 text-sm">
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">Correlation:</span>
              <span className="text-quanteon-text-primary font-mono font-semibold">
                {defaultFormatter(item.value)}
              </span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">Strength:</span>
              <span className="text-quanteon-text-primary">{strength}</span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">Direction:</span>
              <span className={clsx(
                'font-medium',
                item.value > 0 ? 'text-quanteon-secondary' :
                item.value < 0 ? 'text-quanteon-error' : 'text-quanteon-text-muted'
              )}>
                {direction}
              </span>
            </p>
            {item.cluster !== undefined && (
              <p className="flex justify-between border-t border-quanteon-border/30 pt-1.5 mt-1.5">
                <span className="text-quanteon-text-secondary">Cluster:</span>
                <span className="text-quanteon-highlight font-mono">{item.cluster + 1}</span>
              </p>
            )}
          </div>
        </motion.div>
      );
    },
    []
  );

  const description = useMemo(
    () =>
      createChartDescription(
        'Correlation heatmap',
        data.variables.length * data.variables.length,
        `Showing ${data.variables.length} variables with ${colorScale} color scale. ${cluster ? 'Clustered' : 'Original'} order.`
      ),
    [data.variables.length, colorScale, cluster]
  );

  const chartWidth = width ?? containerWidth ?? config.width;
  const cellSize = Math.min(
    (config.width - config.margin.left - config.margin.right) / data.variables.length,
    (config.height - config.margin.top - config.margin.bottom) / data.variables.length
  );

  const getCellColor = useCallback(
    (value: number, isFocused: boolean, isDiagonal: boolean): string => {
      if (isDiagonal) return QUANTEON_COLORS.bgElevated;
      if (isFocused) return QUANTEON_COLORS.highlight;
      if (colorScale === 'sequential') {
        return getSequentialColor(Math.abs(value));
      }
      return getDivergingColor(value, minValue, maxValue);
    },
    [colorScale, minValue, maxValue]
  );

  const getSequentialColor = (value: number): string => {
    const clamped = Math.max(0, Math.min(1, value));
    const colors = QUANTEON_COLORS.sequential;
    const index = Math.floor(clamped * (colors.length - 1));
    return colors[index];
  };

  const handleCellClick = useCallback(
    (row: number, col: number) => {
      setFocusedCell((prev) => (prev?.row === row && prev?.col === col ? null : { row, col }));
    },
    []
  );

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx('w-full', className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, 'correlation-heatmap')}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Correlation Heatmap</h3>
          <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
            <button
              type="button"
              onClick={() => setSortOrder('original')}
              className={clsx(
                'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                sortOrder === 'original'
                  ? 'bg-quanteon-primary text-white'
                  : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
              )}
              aria-pressed={sortOrder === 'original'}
            >
              Original
            </button>
            <button
              type="button"
              onClick={() => setSortOrder('alphabetical')}
              className={clsx(
                'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                sortOrder === 'alphabetical'
                  ? 'bg-quanteon-primary text-white'
                  : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
              )}
              aria-pressed={sortOrder === 'alphabetical'}
            >
              Alphabetical
            </button>
            {data.clusters && (
              <button
                type="button"
                onClick={() => setSortOrder('cluster')}
                className={clsx(
                  'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                  sortOrder === 'cluster'
                    ? 'bg-quanteon-primary text-white'
                    : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
                )}
                aria-pressed={sortOrder === 'cluster'}
              >
                Clustered
              </button>
            )}
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer ml-2">
              <input
                type="checkbox"
                checked={showValues}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Values
            </label>
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="correlation-heatmap" />
      </div>

      <div className="relative" style={{ width: chartWidth, height: config.height }}>
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            {/* Heatmap Cells */}
            <g>
              {cells.map((cell) => (
                <motion.rect
                  key={`cell-${cell.row}-${cell.col}`}
                  x={config.margin.left + cell.col * cellSize}
                  y={config.margin.top + cell.row * cellSize}
                  width={cellSize}
                  height={cellSize}
                  fill={getCellColor(cell.value, cell.isFocused, cell.isDiagonal)}
                  stroke={cell.isFocused ? QUANTEON_COLORS.highlightLight : QUANTEON_COLORS.border}
                  strokeWidth={cell.isFocused ? 2 : 0.5}
                  rx={2}
                  ry={2}
                  initial={{ opacity: 0, scale: 0.8 }}
                  animate={{ opacity: 1, scale: 1 }}
                  transition={{ delay: (cell.row + cell.col) * 0.01, duration: 0.3 }}
                  onClick={() => handleCellClick(cell.row, cell.col)}
                  style={{ cursor: 'pointer' }}
                />
              ))}

              {showValues && cells.map((cell) => (
                !cell.isDiagonal && Math.abs(cell.value) > 0.05 && (
                  <motion.text
                    key={`text-${cell.row}-${cell.col}`}
                    x={config.margin.left + cell.col * cellSize + cellSize / 2}
                    y={config.margin.top + cell.row * cellSize + cellSize / 2 + 4}
                    fill={
                      Math.abs(cell.value) > 0.5
                        ? QUANTEON_COLORS.bg
                        : QUANTEON_COLORS.textPrimary
                    }
                    fontSize={Math.max(8, cellSize * 0.35)}
                    fontFamily="var(--font-mono)"
                    fontWeight={500}
                    textAnchor="middle"
                    dominantBaseline="middle"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    transition={{ delay: (cell.row + cell.col) * 0.01 + 0.2 }}
                  >
                    {cell.value.toFixed(2)}
                  </motion.text>
                )
              ))}
            </g>

            {/* Row labels (Y-axis) */}
            <g>
              {data.variables.map((v, i) => (
                <text
                  key={`ylabel-${i}`}
                  x={config.margin.left - 8}
                  y={config.margin.top + i * cellSize + cellSize / 2 + 4}
                  fill={QUANTEON_COLORS.textSecondary}
                  fontSize={11}
                  fontFamily="var(--font-mono)"
                  textAnchor="end"
                  dominantBaseline="middle"
                >
                  {data.variableLabels?.[v] ?? v}
                </text>
              ))}
            </g>

            {/* Column labels (X-axis) - rotated */}
            <g>
              {data.variables.map((v, i) => (
                <text
                  key={`xlabel-${i}`}
                  x={config.margin.left + i * cellSize + cellSize / 2}
                  y={config.margin.top + data.variables.length * cellSize + 16}
                  fill={QUANTEON_COLORS.textSecondary}
                  fontSize={11}
                  fontFamily="var(--font-mono)"
                  textAnchor="middle"
                  dominantBaseline="hanging"
                  transform={`rotate(-45, ${config.margin.left + i * cellSize + cellSize / 2}, ${config.margin.top + data.variables.length * cellSize + 16})`}
                >
                  {data.variableLabels?.[v] ?? v}
                </text>
              ))}
            </g>

            {/* Color Scale Legend */}
            <g transform={`translate(${config.width - 80}, ${config.margin.top})`}>
              <defs>
                <linearGradient id="heatmap-legend-gradient" x1="0" y1="1" x2="0" y2="0">
                  {colorScale === 'diverging' ? (
                    QUANTEON_COLORS.diverging.map((color, idx) => (
                      <stop
                        key={idx}
                        offset={`${(idx / (QUANTEON_COLORS.diverging.length - 1)) * 100}%`}
                        stopColor={color}
                      />
                    ))
                  ) : (
                    QUANTEON_COLORS.sequential.map((color, idx) => (
                      <stop
                        key={idx}
                        offset={`${(idx / (QUANTEON_COLORS.sequential.length - 1)) * 100}%`}
                        stopColor={color}
                      />
                    ))
                  )}
                </linearGradient>
              </defs>
              <rect
                x={0}
                y={0}
                width={20}
                height={150}
                fill="url(#heatmap-legend-gradient)"
                rx={2}
                ry={2}
              />
              <text
                x={25}
                y={10}
                fill={QUANTEON_COLORS.textSecondary}
                fontSize={10}
                fontFamily="var(--font-mono)"
                textAnchor="start"
              >
                {maxValue.toFixed(1)}
              </text>
              <text
                x={25}
                y={80}
                fill={QUANTEON_COLORS.textMuted}
                fontSize={10}
                fontFamily="var(--font-mono)"
                textAnchor="start"
              >
                {(minValue + maxValue) / 2 >= 0 ? '0' : '0'}
              </text>
              <text
                x={25}
                y={155}
                fill={QUANTEON_COLORS.textSecondary}
                fontSize={10}
                fontFamily="var(--font-mono)"
                textAnchor="start"
              >
                {minValue.toFixed(1)}
              </text>
            </g>

            {/* Animated focus indicator */}
            <AnimatePresence>
              {focusedCell && (
                <motion.rect
                  key={`focus-${focusedCell.row}-${focusedCell.col}`}
                  x={config.margin.left + focusedCell.col * cellSize - 1}
                  y={config.margin.top + focusedCell.row * cellSize - 1}
                  width={cellSize + 2}
                  height={cellSize + 2}
                  fill="none"
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={2}
                  strokeDasharray="4 4"
                  rx={3}
                  ry={3}
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  exit={{ opacity: 0 }}
                />
              )}
            </AnimatePresence>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Cluster Legend */}
      {data.clusters && (
        <div className="mt-3 flex flex-wrap items-center gap-3 text-sm">
          <span className="text-quanteon-text-secondary">Clusters:</span>
          {Array.from(new Set(data.clusters))
            .sort((a, b) => a - b)
            .map((clusterId) => (
              <span
                key={clusterId}
                className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-quanteon-bg-elevated border border-quanteon-border/50"
              >
                <span
                  className="w-2.5 h-2.5 rounded-full"
                  style={{
                    background: QUANTEON_COLORS.series[clusterId % QUANTEON_COLORS.series.length],
                  }}
                />
                <span className="text-quanteon-text-primary font-mono">
                  Cluster {clusterId + 1}
                </span>
              </span>
            ))}
        </div>
      )}
    </motion.div>
  );
};

export default CorrelationHeatmap;