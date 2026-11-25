/**
 * SobolChart - First-order vs Total-order sensitivity indices
 * Features: grouped horizontal bars, confidence intervals, sorting, export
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
  ErrorBar,
  Label,
  Legend,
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
} from '../charts/chartUtils';
import { ExportButton } from '../charts/ExportButton';
import clsx from 'clsx';

export interface SobolIndex {
  parameter: string;
  firstOrder: number;
  firstOrderConf?: [number, number];
  totalOrder: number;
  totalOrderConf?: [number, number];
  label?: string;
}

interface SobolChartProps extends BaseChartProps {
  data: SobolIndex[];
  maxBars?: number;
  sortBy?: 'first' | 'total' | 'parameter' | 'interaction';
  showConfidenceIntervals?: boolean;
  showInteraction?: boolean;
  animationDuration?: number;
}

export const SobolChart: React.FC<SobolChartProps> = ({
  data,
  maxBars = 20,
  sortBy = 'total',
  showConfidenceIntervals = true,
  showInteraction = true,
  width,
  height = 450,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 500,
  className,
  'aria-label': ariaLabel = 'Sobol sensitivity indices chart',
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
    const getInteraction = (d: SobolIndex) => Math.max(0, d.totalOrder - d.firstOrder);

    switch (sortBy) {
      case 'first':
        sorted.sort((a, b) =>
          sortDirection === 'desc' ? b.firstOrder - a.firstOrder : a.firstOrder - b.firstOrder
        );
        break;
      case 'total':
        sorted.sort((a, b) =>
          sortDirection === 'desc' ? b.totalOrder - a.totalOrder : a.totalOrder - b.totalOrder
        );
        break;
      case 'interaction':
        sorted.sort((a, b) =>
          sortDirection === 'desc' ? getInteraction(b) - getInteraction(a) : getInteraction(a) - getInteraction(b)
        );
        break;
      case 'parameter':
        sorted.sort((a, b) =>
          sortDirection === 'desc'
            ? a.parameter.localeCompare(b.parameter)
            : b.parameter.localeCompare(a.parameter)
        );
        break;
    }
    return sorted.slice(0, maxBars).map((d, i) => ({
      ...d,
      index: i,
      label: d.label ?? d.parameter,
      interaction: getInteraction(d),
      isFocused: i === focusedIndex,
    }));
  }, [data, maxBars, sortBy, sortDirection, focusedIndex]);

  const maxValue = useMemo(() =>
    Math.max(...chartData.map(d => Math.max(d.totalOrder, d.firstOrder)) * 1.15, 1),
    [chartData]
  );

  // Keyboard navigation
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
    ({ active, payload }: { active?: boolean; payload?: Array<{ value: number; name: string; payload: typeof chartData[0] }> }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      if (!item) return null;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            'bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg',
            'min-w-[260px]'
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm font-semibold mb-2">
            {item.label}
          </p>
          <div className="space-y-2 text-sm">
            <div className="flex items-center gap-2">
              <div className="w-3 h-3 rounded" style={{ background: QUANTEON_COLORS.primary }} />
              <span className="text-quanteon-text-secondary">First Order (Sᵢ):</span>
              <span className="text-quanteon-primary font-mono font-semibold ml-auto">
                {defaultFormatter(item.firstOrder)}
              </span>
            </div>
            {item.firstOrderConf && showConfidenceIntervals && (
              <div className="ml-5 text-quanteon-text-muted text-xs">
                CI: [{defaultFormatter(item.firstOrderConf[0])}, {defaultFormatter(item.firstOrderConf[1])}]
              </div>
            )}

            <div className="flex items-center gap-2">
              <div className="w-3 h-3 rounded" style={{ background: QUANTEON_COLORS.secondary }} />
              <span className="text-quanteon-text-secondary">Total Order (Sₜᵢ):</span>
              <span className="text-quanteon-secondary font-mono font-semibold ml-auto">
                {defaultFormatter(item.totalOrder)}
              </span>
            </div>
            {item.totalOrderConf && showConfidenceIntervals && (
              <div className="ml-5 text-quanteon-text-muted text-xs">
                CI: [{defaultFormatter(item.totalOrderConf[0])}, {defaultFormatter(item.totalOrderConf[1])}]
              </div>
            )}

            {showInteraction && item.interaction > 0.001 && (
              <div className="border-t border-quanteon-border/30 pt-2 mt-2">
                <div className="flex items-center gap-2">
                  <div className="w-3 h-3 rounded" style={{ background: QUANTEON_COLORS.highlight }} />
                  <span className="text-quanteon-text-secondary">Interaction:</span>
                  <span className="text-quanteon-highlight font-mono font-semibold ml-auto">
                    {defaultFormatter(item.interaction)}
                  </span>
                </div>
                <div className="ml-5 text-quanteon-text-muted text-xs">
                  {(item.interaction / item.totalOrder * 100).toFixed(1)}% of total effect
                </div>
              </div>
            )}
          </div>
        </motion.div>
      );
    },
    [showConfidenceIntervals, showInteraction]
  );

  const description = useMemo(
    () =>
      createChartDescription(
        'Sobol sensitivity indices',
        chartData.length * 2,
        `First-order vs total-order indices for ${chartData.length} parameters. Sorted by ${sortBy} order ${sortDirection === 'desc' ? 'descending' : 'ascending'}.`
      ),
    [chartData.length, sortBy, sortDirection]
  );

  const chartWidth = width ?? containerWidth ?? config.width;
  const barHeight = Math.max(22, Math.min(32, (config.height - config.margin.top - config.margin.bottom) / Math.max(chartData.length, 1) - 4));
  const groupGap = 4;

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx('w-full', className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, 'sobol-chart')}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4 flex-wrap">
          <h3 className="text-quanteon-text-primary font-semibold">Sobol Indices</h3>
          <div className="flex items-center gap-1 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
            {(['first', 'total', 'interaction', 'parameter'] as const).map((option) => (
              <button
                key={option}
                type="button"
                onClick={() => {
                  setSortBy(option);
                  setSortDirection('desc');
                }}
                className={clsx(
                  'px-2.5 py-1 rounded text-sm font-medium transition-colors',
                  sortBy === option
                    ? 'bg-quanteon-primary text-white'
                    : 'text-quanteon-text-secondary hover:text-quanteon-text-primary'
                )}
                aria-pressed={sortBy === option}
              >
                {option.charAt(0).toUpperCase() + option.slice(1)}
              </button>
            ))}
          </div>
          <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated ml-2">
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showConfidenceIntervals}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              CI
            </label>
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showInteraction}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Interaction
            </label>
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="sobol-indices" />
      </div>

      <div className="relative" style={{ width: chartWidth, height: config.height }}>
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <defs>
              <linearGradient id="first-order-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.primary} stopOpacity={0.85} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.primary} stopOpacity={0.5} />
              </linearGradient>
              <linearGradient id="total-order-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.85} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.secondary} stopOpacity={0.5} />
              </linearGradient>
              <linearGradient id="interaction-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.highlight} stopOpacity={0.7} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.highlight} stopOpacity={0.3} />
              </linearGradient>
              <linearGradient id="focused-first-gradient" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stopColor={QUANTEON_COLORS.primaryLight} stopOpacity={1} />
                <stop offset="100%" stopColor={QUANTEON_COLORS.primary} stopOpacity={0.8} />
              </linearGradient>
              <linearGradient id="focused-total-gradient" x1="0" y1="0" x2="1" y2="0">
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
              domain={[0, maxValue]}
              tickFormatter={defaultFormatter}
              tick={{ fill: QUANTEON_COLORS.textSecondary, fontSize: 11, fontFamily: 'var(--font-mono)' }}
              axisLine={{ stroke: QUANTEON_COLORS.border }}
              tickLine={{ stroke: QUANTEON_COLORS.border }}
              label={{
                value: 'Sensitivity Index',
                position: 'insideBottom',
                offset: -35,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 12,
              }}
            />
            <YAxis
              type="category"
              dataKey="label"
              data={chartData}
              width={160}
              tick={{ fill: QUANTEON_COLORS.textPrimary, fontSize: 11, fontFamily: 'var(--font-mono)' }}
              axisLine={false}
              tickLine={false}
              label={{
                value: 'Parameter',
                angle: -90,
                position: 'insideLeft',
                offset: 90,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 12,
              }}
            />
            <Tooltip content={<CustomTooltip />} wrapperStyle={{ pointerEvents: 'none' }} />

            {showLegend && (
              <Legend
                wrapperStyle={{ paddingTop: 10 }}
                formatter={(value) => value}
                iconType="rect"
                iconWidth={16}
                iconHeight={16}
              />
            )}

            {/* First Order Bars */}
            <Bar
              dataKey="firstOrder"
              data={chartData}
              layout="horizontal"
              barSize={barHeight}
              radius={[3, 3, 3, 3]}
              animationDuration={animationDuration}
              animationEasing="easeOutCubic"
              name="First Order (Sᵢ)"
            >
              {chartData.map((entry, index) => (
                <Cell
                  key={`first-${index}`}
                  fill={
                    entry.isFocused
                      ? 'url(#focused-first-gradient)'
                      : 'url(#first-order-gradient)'
                  }
                  stroke={
                    entry.isFocused ? QUANTEON_COLORS.primaryLight : QUANTEON_COLORS.primary
                  }
                  strokeWidth={entry.isFocused ? 2 : 1}
                />
              ))}

              {/* Confidence Intervals for First Order */}
              {showConfidenceIntervals &&
                chartData.map((entry, index) =>
                  entry.firstOrderConf ? (
                    <ErrorBar
                      key={`first-ci-${index}`}
                      x={entry.firstOrder}
                      y={index}
                      width={barHeight}
                      direction="x"
                      stroke={QUANTEON_COLORS.primary}
                      strokeWidth={1.5}
                      offset={barHeight / 2}
                      data={[
                        { x: entry.firstOrderConf[0] },
                        { x: entry.firstOrderConf[1] },
                      ]}
                    />
                  ) : null
                )}
            </Bar>

            {/* Total Order Bars (behind first order) */}
            <Bar
              dataKey="totalOrder"
              data={chartData}
              layout="horizontal"
              barSize={barHeight + groupGap * 2}
              radius={[3, 3, 3, 3]}
              animationDuration={animationDuration}
              animationEasing="easeOutCubic"
              name="Total Order (Sₜᵢ)"
            >
              {chartData.map((entry, index) => (
                <Cell
                  key={`total-${index}`}
                  fill={
                    entry.isFocused
                      ? 'url(#focused-total-gradient)'
                      : 'url(#total-order-gradient)'
                  }
                  stroke={
                    entry.isFocused ? QUANTEON_COLORS.secondaryLight : QUANTEON_COLORS.secondary
                  }
                  strokeWidth={entry.isFocused ? 2 : 1}
                />
              ))}

              {/* Confidence Intervals for Total Order */}
              {showConfidenceIntervals &&
                chartData.map((entry, index) =>
                  entry.totalOrderConf ? (
                    <ErrorBar
                      key={`total-ci-${index}`}
                      x={entry.totalOrder}
                      y={index}
                      width={barHeight + groupGap * 2}
                      direction="x"
                      stroke={QUANTEON_COLORS.secondary}
                      strokeWidth={1.5}
                      offset={barHeight / 2 + groupGap}
                      data={[
                        { x: entry.totalOrderConf[0] },
                        { x: entry.totalOrderConf[1] },
                      ]}
                    />
                  ) : null
                )}
            </Bar>

            {/* Interaction Bars (stacked on top of first order) */}
            {showInteraction &&
              chartData.map((entry, index) =>
                entry.interaction > 0.001 ? (
                  <Bar
                    key={`interaction-${index}`}
                    dataKey="interaction"
                    data={[entry]}
                    layout="horizontal"
                    barSize={barHeight}
                    radius={[0, 3, 3, 0]}
                    animationDuration={animationDuration}
                    animationEasing="easeOutCubic"
                    stackId="interaction"
                    name={`Interaction (${entry.label})`}
                  >
                    <Cell
                      fill="url(#interaction-gradient)"
                      stroke={QUANTEON_COLORS.highlight}
                      strokeWidth={1}
                    />
                  </Bar>
                ) : null
              )}

            {/* Value Labels */}
            {chartData.map((entry, index) => (
              <g key={`labels-${index}`}>
                <Label
                  value={defaultFormatter(entry.firstOrder)}
                  position={{
                    x: entry.firstOrder + 0.015 * maxValue,
                    y: index * (barHeight + groupGap * 2) + config.margin.top + barHeight / 2,
                  }}
                  fill={QUANTEON_COLORS.textMuted}
                  fontSize={10}
                  fontFamily="var(--font-mono)"
                  textAnchor="start"
                />
                <Label
                  value={defaultFormatter(entry.totalOrder)}
                  position={{
                    x: entry.totalOrder + 0.015 * maxValue,
                    y: index * (barHeight + groupGap * 2) + config.margin.top + barHeight / 2 + groupGap,
                  }}
                  fill={QUANTEON_COLORS.textMuted}
                  fontSize={10}
                  fontFamily="var(--font-mono)"
                  textAnchor="start"
                />
              </g>
            ))}

            {/* Reference line at 0 */}
            <ReferenceLine
              x={0}
              stroke={QUANTEON_COLORS.border}
              strokeWidth={1}
            />

            {/* Animated focus indicator */}
            <AnimatePresence>
              {focusedIndex !== null && chartData[focusedIndex] && (
                <motion.rect
                  key={`focus-${focusedIndex}`}
                  x={config.margin.left}
                  y={focusedIndex * (barHeight + groupGap * 2) + config.margin.top - groupGap}
                  width={config.width - config.margin.left - config.margin.right}
                  height={barHeight + groupGap * 2 + 4}
                  fill={QUANTEON_COLORS.highlight}
                  fillOpacity={0.1}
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
      <div className="flex items-center gap-6 mt-3 text-sm">
        <div className="flex items-center gap-2">
          <div className="w-5 h-3 rounded" style={{ background: 'linear-gradient(90deg, ' + QUANTEON_COLORS.primary + ', ' + QUANTEON_COLORS.primary + ')' }} />
          <span className="text-quanteon-text-secondary">First Order (Sᵢ)</span>
        </div>
        <div className="flex items-center gap-2">
          <div className="w-5 h-3 rounded" style={{ background: 'linear-gradient(90deg, ' + QUANTEON_COLORS.secondary + ', ' + QUANTEON_COLORS.secondary + ')' }} />
          <span className="text-quanteon-text-secondary">Total Order (Sₜᵢ)</span>
        </div>
        {showInteraction && (
          <div className="flex items-center gap-2">
            <div className="w-5 h-3 rounded" style={{ background: 'linear-gradient(90deg, ' + QUANTEON_COLORS.highlight + ', ' + QUANTEON_COLORS.highlight + ')' }} />
            <span className="text-quanteon-text-secondary">Interaction</span>
          </div>
        )}
        {showConfidenceIntervals && (
          <div className="flex items-center gap-2 ml-auto">
            <div className="w-5 h-1" style={{ background: QUANTEON_COLORS.textMuted, borderRadius: '1px' }} />
            <span className="text-quanteon-text-secondary">95% CI</span>
          </div>
        )}
      </div>
    </motion.div>
  );
};

export default SobolChart;