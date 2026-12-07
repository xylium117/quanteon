/**
 * HistogramChart - Frequency/Density histogram with statistical overlays
 * Features: bins toggle, density/frequency, mean/median/CI lines, tooltips
 */

import {
  ResponsiveContainer,
  ComposedChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
  Line,
  ReferenceLine,
  Cell,
} from "recharts";
import { useMemo, useRef, useCallback, useEffect, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  HistogramData,
  DescriptiveStatistics,
  ChartConfig,
  QUANTEON_COLORS,
  getSeriesColor,
  createValueFormatter,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  calculateMean,
  calculateMedian,
  useContainerSize,
  useKeyboardNavigation,
  BaseChartProps,
  easeOutCubic,
} from "./chartUtils";
import { ExportButton } from "./ExportButton";
import clsx from "clsx";

interface HistogramChartProps extends BaseChartProps {
  data: HistogramData;
  statistics?: DescriptiveStatistics;
  showDensity?: boolean;
  showMean?: boolean;
  showMedian?: boolean;
  showConfidenceInterval?: boolean;
  binCount?: number;
  animationDuration?: number;
}

const countFormatter = createValueFormatter({ decimals: 0 });
const densityFormatter = createValueFormatter({ decimals: 4 });

export const HistogramChart: React.FC<HistogramChartProps> = ({
  data,
  statistics,
  showDensity = false,
  showMean = true,
  showMedian = true,
  showConfidenceInterval = true,
  width,
  height = 400,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 500,
  className,
  "aria-label": ariaLabel = "Histogram chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedBin, setFocusedBin] = useState<number | null>(null);

  // Prepare histogram data for Recharts
  const chartData = useMemo(() => {
    const { bins, counts, density, binEdges } = data;
    return bins.map((binCenter, i) => ({
      x: binCenter,
      binIndex: i,
      count: counts[i],
      density: density[i],
      binStart: binEdges[i],
      binEnd: binEdges[i + 1],
      binWidth: binEdges[i + 1] - binEdges[i],
      isFocused: i === focusedBin,
    }));
  }, [data, focusedBin]);

  const yKey = showDensity ? "density" : "count";
  const yFormatter = showDensity ? densityFormatter : countFormatter;
  const yLabel = showDensity ? "Density" : "Frequency";

  // Statistical reference lines
  const meanValue = statistics?.mean ?? calculateMean(data.bins);
  const medianValue = statistics?.median ?? calculateMedian(data.bins);
  const ci = statistics?.confidenceInterval;

  // Keyboard navigation for bins
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: data.bins.length,
    currentIndex: focusedBin ?? -1,
    onIndexChange: setFocusedBin,
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        onExport?.(format);
      }
    },
    [onExport],
  );

  // Custom tooltip
  const CustomTooltip = useCallback(
    ({
      active,
      payload,
      label,
    }: {
      active?: boolean;
      payload?: Array<{
        value: number;
        name: string;
        payload: Record<string, unknown>;
      }>;
      label?: string;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload as (typeof chartData)[0];
      if (!item) return null;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[200px]",
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm mb-2">
            Bin: [{defaultFormatter(item.binStart)},{" "}
            {defaultFormatter(item.binEnd)}]
          </p>
          <p className="text-quanteon-text-primary font-mono text-sm mb-1">
            {showDensity ? "Density" : "Count"}:{" "}
            <span className="font-semibold text-quanteon-primary">
              {yFormatter(item[yKey as "count" | "density"])}
            </span>
          </p>
          <p className="text-quanteon-text-secondary text-xs">
            Width: {defaultFormatter(item.binWidth)}
          </p>
        </motion.div>
      );
    },
    [showDensity],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Histogram",
        data.bins.length,
        `Showing ${showDensity ? "density" : "frequency"} distribution across ${data.bins.length} bins. Mean: ${defaultFormatter(meanValue)}, Median: ${defaultFormatter(medianValue)}.`,
      ),
    [data.bins.length, showDensity, meanValue, medianValue],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "histogram-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Histogram
          </h3>
          <div className="flex items-center gap-2 border border-quanteon-border rounded-lg p-1 bg-quanteon-bg-elevated">
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showDensity}
                onChange={(e) => {
                  // This would be controlled by parent in real usage
                }}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Density
            </label>
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="histogram" />
      </div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <ComposedChart data={chartData} margin={config.margin}>
              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={false}
                horizontal={showGrid}
              />
              <XAxis
                dataKey="x"
                type="number"
                tickFormatter={defaultFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: "Value",
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                tickFormatter={yFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: yLabel,
                  angle: -90,
                  position: "insideLeft",
                  offset: 35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <Tooltip
                content={<CustomTooltip />}
                wrapperStyle={{ pointerEvents: "none" }}
              />

              {showLegend && (
                <Legend
                  wrapperStyle={{ paddingTop: 20 }}
                  formatter={(value) => value}
                  iconType="circle"
                />
              )}

              {/* Histogram Bars */}
              <Bar
                dataKey={yKey}
                barSize={data.binEdges[1] - data.binEdges[0] - 1}
                radius={[3, 3, 0, 0]}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              >
                {chartData.map((entry, index) => (
                  <Cell
                    key={`bin-${index}`}
                    fill={
                      entry.isFocused
                        ? QUANTEON_COLORS.highlight
                        : showDensity
                          ? `url(#density-gradient)`
                          : QUANTEON_COLORS.primary
                    }
                    stroke={
                      entry.isFocused
                        ? QUANTEON_COLORS.highlightLight
                        : QUANTEON_COLORS.primaryLight
                    }
                    strokeWidth={entry.isFocused ? 2 : 1}
                  />
                ))}

                {/* Gradient definition for density mode */}
                <defs>
                  <linearGradient
                    id="density-gradient"
                    x1="0"
                    y1="0"
                    x2="0"
                    y2="1"
                  >
                    <stop
                      offset="0%"
                      stopColor={QUANTEON_COLORS.primary}
                      stopOpacity={0.9}
                    />
                    <stop
                      offset="100%"
                      stopColor={QUANTEON_COLORS.secondary}
                      stopOpacity={0.5}
                    />
                  </linearGradient>
                </defs>
              </Bar>

              {/* Mean Reference Line */}
              {showMean && (
                <ReferenceLine
                  x={meanValue}
                  stroke={QUANTEON_COLORS.secondary}
                  strokeWidth={2}
                  strokeDasharray="5 5"
                  label={{
                    value: `Mean: ${defaultFormatter(meanValue)}`,
                    position: "top",
                    fill: QUANTEON_COLORS.secondary,
                    fontSize: 11,
                    fontFamily: "var(--font-mono)",
                    background: {
                      fill: QUANTEON_COLORS.bgElevated,
                      padding: 2,
                      radius: 2,
                    },
                  }}
                />
              )}

              {/* Median Reference Line */}
              {showMedian && (
                <ReferenceLine
                  x={medianValue}
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={2}
                  strokeDasharray="8 4"
                  label={{
                    value: `Median: ${defaultFormatter(medianValue)}`,
                    position: "bottom",
                    fill: QUANTEON_COLORS.highlight,
                    fontSize: 11,
                    fontFamily: "var(--font-mono)",
                    background: {
                      fill: QUANTEON_COLORS.bgElevated,
                      padding: 2,
                      radius: 2,
                    },
                  }}
                />
              )}

              {/* Confidence Interval */}
              {showConfidenceInterval && ci && (
                <>
                  <ReferenceLine
                    x={ci.lower}
                    stroke={QUANTEON_COLORS.warning}
                    strokeWidth={1.5}
                    strokeDasharray="3 3"
                    label={{
                      value: `CI Lower: ${defaultFormatter(ci.lower)}`,
                      position: "top",
                      fill: QUANTEON_COLORS.warning,
                      fontSize: 10,
                      fontFamily: "var(--font-mono)",
                      background: {
                        fill: QUANTEON_COLORS.bgElevated,
                        padding: 1,
                        radius: 2,
                      },
                    }}
                  />
                  <ReferenceLine
                    x={ci.upper}
                    stroke={QUANTEON_COLORS.warning}
                    strokeWidth={1.5}
                    strokeDasharray="3 3"
                    label={{
                      value: `CI Upper: ${defaultFormatter(ci.upper)}`,
                      position: "top",
                      fill: QUANTEON_COLORS.warning,
                      fontSize: 10,
                      fontFamily: "var(--font-mono)",
                      background: {
                        fill: QUANTEON_COLORS.bgElevated,
                        padding: 1,
                        radius: 2,
                      },
                    }}
                  />
                </>
              )}

              {/* Animated focus indicator */}
              <AnimatePresence>
                {focusedBin !== null && (
                  <motion.line
                    key={`focus-${focusedBin}`}
                    x1={chartData[focusedBin].binStart}
                    x2={chartData[focusedBin].binEnd}
                    y1={0}
                    y2={
                      config.height - config.margin.top - config.margin.bottom
                    }
                    stroke={QUANTEON_COLORS.highlight}
                    strokeWidth={2}
                    strokeDasharray="4 4"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                  />
                )}
              </AnimatePresence>
            </ComposedChart>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Statistics Summary */}
      {(statistics || showMean || showMedian) && (
        <div className="mt-4 grid grid-cols-2 md:grid-cols-4 gap-3 text-sm">
          {showMean && (
            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
              <p className="text-quanteon-text-secondary text-xs mb-1">Mean</p>
              <p className="text-quanteon-primary font-mono font-semibold">
                {defaultFormatter(meanValue)}
              </p>
            </div>
          )}
          {showMedian && (
            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
              <p className="text-quanteon-text-secondary text-xs mb-1">
                Median
              </p>
              <p className="text-quanteon-highlight font-mono font-semibold">
                {defaultFormatter(medianValue)}
              </p>
            </div>
          )}
          {showConfidenceInterval && ci && (
            <>
              <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                <p className="text-quanteon-text-secondary text-xs mb-1">
                  CI Lower (95%)
                </p>
                <p className="text-quanteon-warning font-mono font-semibold">
                  {defaultFormatter(ci.lower)}
                </p>
              </div>
              <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                <p className="text-quanteon-text-secondary text-xs mb-1">
                  CI Upper (95%)
                </p>
                <p className="text-quanteon-warning font-mono font-semibold">
                  {defaultFormatter(ci.upper)}
                </p>
              </div>
            </>
          )}
        </div>
      )}
    </motion.div>
  );
};

export default HistogramChart;
