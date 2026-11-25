/**
 * TornadoChart - Horizontal bar chart for sensitivity analysis
 * Features: base value line, low/high bars, impact sorting, tooltips, export
 */

import {
  ResponsiveContainer,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
  Cell,
  Label,
} from 'recharts';
import { useMemo, useRef, useCallback, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import {
  TornadoPoint,
  QUANTEON_COLORS,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  useKeyboardNavigation,
  BaseChartProps,
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';

interface TornadoChartProps extends BaseChartProps {
  data: TornadoPoint[];
  baseValue?: number;
  maxBars?: number;
  showImpact?: boolean;
  sortBy?: 'impact' | 'parameter';
  animationDuration?: number;
}

const impactFormatter = (value: number): string => {
  if (!Number.isFinite(value)) return '—';
  if (Math.abs(value) >= 1e6) return (value / 1e6).toFixed(2) + 'M';
  if (Math.abs(value) >= 1e3) return (value / 1e3).toFixed(2) + 'K';
  return value.toFixed(3);
};

export const TornadoChart: React.FC<TornadoChartProps> = ({
  data,
  baseValue = 0,
  maxBars = 15,
  showImpact = true,
  sortBy = 'impact',
  width,
  height = 400,
  margin,
  showGrid = true,
  showLegend = false,
  animationDuration = 500,
  className,
  'aria-label': ariaLabel = 'Tornado chart showing parameter sensitivity',
  'aria-describedby': ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedIndex, setFocusedIndex] = useState<number | null>(null);
  const [sortDirection, setSortDirection] = useState<'asc' | 'desc'>('desc');

  // Sort and limit data
  const chartData = useMemo(() => {
    let sorted = [...data];
    if (sortBy === 'impact') {
      sorted.sort((a, b) => sortDirection === 'desc' ? b.impact - a.impact : a.impact - b.impact);
    } else {
      sorted.sort((a, b) => sortDirection === 'desc'
        ? a.parameter.localeCompare(b.parameter)
        : b.parameter.localeCompare(a.parameter));
    }
    return sorted.slice(0, maxBars).map((d, i) => ({
      ...d,
      index: i,
      isFocused: i === focusedIndex,
      lowDiff: d.baseValue - d.lowValue,
      highDiff: d.highValue - d.baseValue,
    }));
  }, [data, maxBars, sortBy, sortDirection, focusedIndex]);

  const maxImpact = useMemo(() =>
    Math.max(...chartData.map(d => Math.max(Math.abs(d.lowDiff), Math.abs(d.highDiff)))),
    [chartData]
  );

  // Keyboard navigation for bars
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: chartData.length,
    currentIndex: focusedIndex ?? -1,
    onIndexChange: setFocusedIndex,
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
    ({ active, payload, label }: { active?: boolean; payload?: Array<{ value: number; name: string; payload: typeof chartData[0] }>; label?: string }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      if (!item) return null;

      const lowImpact = item.baseValue - item.lowValue;
      const highImpact = item.highValue - item.baseValue;
      const totalImpact = Math.abs(lowImpact) + Math.abs(highImpact);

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
            {item.parameter}
          </p>
          <div className="space-y-1.5 text-sm">
            <p className="flex justify-between">
              <span className="text-quanteon-text-secondary">Base Value:</span>
              <span className="text-quanteon-text-primary font-mono">{defaultFormatter(item.baseValue)}</span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-error">Low:</span>
              <span className="text-quanteon-text-primary font-mono">{defaultFormatter(item.lowValue)}</span>
            </p>
            <p className="flex justify-between">
              <span className="text-quanteon-secondary">High:</span>
              <span className="text-quanteon-text-primary font-mono">{defaultFormatter(item.highValue)}</span>
            </p>
            <div className="border-t border-quanteon-border/30 pt-1.5 mt-1.5">
              <p className="flex justify-between">
                <span className="text-quanteon-text-secondary">Low Impact:</span>
                <span className="text-quanteon-error font-mono">{impactFormatter(lowImpact)}</span>
              </p>
              <p className="flex justify-between">
                <span className="text-quanteon-text-secondary">High Impact:</span>
                <span className="text-quanteon-secondary font-mono">{impactFormatter(highImpact)}</span>
              </p>
              <p className="flex justify-between font-semibold">
                <span className="text-quanteon-text-primary">Total Impact:</span>
                <span className="text-quanteon-highlight font-mono">{impactFormatter(totalImpact)}</span>
              </p>
            </div>
          </div>
        </motion.div>
      );
    },
    []
  );

  const description = useMemo(
    () =>
      createChartDescription(
        'Tornado (sensitivity)',
        chartData.length,
        `Showing top ${chartData.length} parameters by impact on output. Base value: ${defaultFormatter(baseValue)}.`
      ),
    [chartData.length, baseValue]
  );

  const chartWidth = width ?? containerWidth ?? config.width;
  const barHeight = Math.max(24, Math.min(36, (config.height - config.margin.top - config.margin.bottom) / Math.max(chartData.length, 1) - 4));

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx('w-full', className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, 'tornado-chart')}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Tornado Chart</h3>
          <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
            <button
              type="button"
              onClick={() => setSortDirection(d => d === 'asc' ? 'desc' : 'asc')}
              className={clsx(
                'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                sortBy === 'impact'
                  ? 'bg-quanteon-primary text-white'
                  : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
              )}
              aria-pressed={sortBy === 'impact'}
            >
              Sort by Impact {sortDirection === 'desc' ? '↓' : '↑'}
            </button>
            <button
              type="button"
              onClick={() => setSortDirection(d => d === 'asc' ? 'desc' : 'asc')}
              className={clsx(
                'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                sortBy === 'parameter'
                  ? 'bg-quanteon-primary text-white'
                  : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
              )}
              aria-pressed={sortBy === 'parameter'}
            >
              Sort by Name {sortDirection === 'desc' ? '↓' : '↑'}
            </button>
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="tornado-chart" />
      </div>

      <div className="relative" style={{ width: chartWidth, height: config.height }}>
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <defs>
              <linearGradient id="low-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.error} stopOpacity={0.8} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.error} stopOpacity={0.4} />
              </linearGradient>
              <linearGradient id="high-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.8} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.4} />
              </linearGradient>
              <linearGradient id="focused-low-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.errorLight} stopOpacity={1} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.error} stopOpacity={0.8} />
              </linearGradient>
              <linearGradient id="focused-high-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.secondaryLight} stopOpacity={1} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.8} />
              </linearGradient>
            </defs>

            <CartesianGrid
              strokeDasharray="3 3"
              stroke={QUANTEON_COLORS.border}
              vertical={showGrid}
              horizontal={false}
            />
            <XAxis
              type="number"
              domain={[
                baseValue - maxImpact * 1.1,
                baseValue + maxImpact * 1.1,
              ]}
              tickFormatter={defaultFormatter}
              tick={{ fill: QUANTEON_COLORS.textSecondary, fontSize: 11, fontFamily: 'var(--font-mono)' }}
              axisLine={{ stroke: QUANTEON_COLORS.border }}
              tickLine={{ stroke: QUANTEON_COLORS.border }}
              label={{
                value: 'Output Value',
                position: 'insideBottom',
                offset: -35,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 12,
              }}
            />
            <YAxis
              type="category"
              dataKey="parameter"
              data={chartData}
              width={140}
              tick={{ fill: QUANTEON_COLORS.textPrimary, fontSize: 11, fontFamily: 'var(--font-mono)' }}
              axisLine={false}
              tickLine={false}
              label={{
                value: 'Parameter',
                angle: -90,
                position: 'insideLeft',
                offset: 80,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 12,
              }}
            />
            <Tooltip content={<CustomTooltip />} wrapperStyle={{ pointerEvents: 'none' }} />

            {/* Base Value Reference Line */}
            <ReferenceLine
              x={baseValue}
              stroke={QUANTEON_COLORS.highlight}
              strokeWidth={2}
              strokeDasharray="5 5"
              label={{
                value: `Base: ${defaultFormatter(baseValue)}`,
                position: 'top',
                fill: QUANTEON_COLORS.highlight,
                fontSize: 11,
                fontFamily: 'var(--font-mono)',
                background: { fill: QUANTEON_COLORS.bgElevated, padding: 2, radius: 2 },
              }}
            />

            {/* Low Impact Bars (left of base) */}
            <Bar
              dataKey="lowDiff"
              data={chartData}
              layout="horizontal"
              barSize={barHeight}
              radius={[0, 3, 3, 0]}
              animationDuration={animationDuration}
              animationEasing="easeOutCubic"
            >
              {chartData.map((entry, index) => (
                <Cell
                  key={`low-${index}`}
                  fill={
                    entry.isFocused
                      ? 'url(#focused-low-gradient)'
                      : 'url(#low-gradient)'
                  }
                  stroke={
                    entry.isFocused ? QUANTEON_COLORS.errorLight : QUANTEON_COLORS.error
                  }
                  strokeWidth={entry.isFocused ? 2 : 1}
                />
              ))}
            </Bar>

            {/* High Impact Bars (right of base) */}
            <Bar
              dataKey="highDiff"
              data={chartData}
              layout="horizontal"
              barSize={barHeight}
              radius={[3, 0, 0, 3]}
              animationDuration={animationDuration}
              animationEasing="easeOutCubic"
            >
              {chartData.map((entry, index) => (
                <Cell
                  key={`high-${index}`}
                  fill={
                    entry.isFocused
                      ? 'url(#focused-high-gradient)'
                      : 'url(#high-gradient)'
                  }
                  stroke={
                    entry.isFocused ? QUANTEON_COLORS.secondaryLight : QUANTEON_COLORS.secondary
                  }
                  strokeWidth={entry.isFocused ? 2 : 1}
                />
              ))}
            </Bar>

            {/* Impact Value Labels */}
            {showImpact && chartData.map((entry, index) => (
              <Label
                key={`label-${index}`}
                value={
                  Math.abs(entry.lowDiff) > Math.abs(entry.highDiff)
                    ? impactFormatter(entry.lowDiff)
                    : impactFormatter(entry.highDiff)
                }
                position={{
                  x:
                    Math.abs(entry.lowDiff) > Math.abs(entry.highDiff)
                      ? baseValue + entry.lowDiff - Math.sign(entry.lowDiff) * 8
                      : baseValue + entry.highDiff + Math.sign(entry.highDiff) * 8,
                  y: index * (barHeight + 4) + config.margin.top + barHeight / 2,
                }}
                fill={QUANTEON_COLORS.textMuted}
                fontSize={10}
                fontFamily="var(--font-mono)"
                textAnchor={
                  Math.abs(entry.lowDiff) > Math.abs(entry.highDiff) ? 'end' : 'start'
                }
              />
            ))}

            {/* Animated focus indicator */}
            <AnimatePresence>
              {focusedIndex !== null && chartData[focusedIndex] && (
                <motion.rect
                  key={`focus-${focusedIndex}`}
                  x={config.margin.left}
                  y={focusedIndex * (barHeight + 4) + config.margin.top - 2}
                  width={config.width - config.margin.left - config.margin.right}
                  height={barHeight + 4}
                  fill={QUANTEON_COLORS.highlight}
                  fillOpacity={0.15}
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={1}
                  strokeDasharray="4 4"
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  exit={{ opacity: 0 }}
                />
              )}
            </AnimatePresence>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Legend */}
      <div className="flex items-center gap-4 mt-3 text-sm">
        <div className="flex items-center gap-2">
          <div
            className="w-6 h-3 rounded"
            style={{ background: 'linear-gradient(90deg, ' + QUANTEON_COLORS.error + ' 0%, ' + QUANTEON_COLORS.error + ' 100%)' }}
          />
          <span className="text-quanteon-text-secondary">Low Impact</span>
        </div>
        <div className="flex items-center gap-2">
          <div
            className="w-6 h-3 rounded"
            style={{ background: 'linear-gradient(90deg, ' + QUANTEON_COLORS.secondary + ' 0%, ' + QUANTEON_COLORS.secondary + ' 100%)' }}
          />
          <span className="text-quanteon-text-secondary">High Impact</span>
        </div>
        <div className="flex items-center gap-2 ml-auto">
          <div className="w-6 h-1.5" style={{ background: QUANTEON_COLORS.highlight, borderRadius: '1px' }} />
          <span className="text-quanteon-text-secondary">Base Value</span>
        </div>
      </div>
    </motion.div>
  );
};

export default TornadoChart;