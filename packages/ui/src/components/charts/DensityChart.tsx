/**
 * DensityChart - PDF/PMF visualization with theoretical vs empirical comparison
 * Features: multiple series, theoretical vs empirical, bandwidth selection
 */

import {
  ResponsiveContainer,
  ComposedChart,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
  Area,
  ReferenceLine,
} from "recharts";
import { useMemo, useRef, useCallback, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  QUANTEON_COLORS,
  getSeriesColor,
  createValueFormatter,
  defaultFormatter,
  mergeChartConfig,
  createChartAriaProps,
  createChartDescription,
  useContainerSize,
  useKeyboardNavigation,
  BaseChartProps,
  easeOutCubic,
} from "./chartUtils";
import { ExportButton } from "./ExportButton";
import clsx from "clsx";

export interface DensitySeries {
  id: string;
  name: string;
  data: Array<{ x: number; y: number }>;
  color?: string;
  isTheoretical?: boolean;
  lineType?: "solid" | "dashed" | "dotted";
  lineWidth?: number;
  showArea?: boolean;
  opacity?: number;
}

interface DensityChartProps extends BaseChartProps {
  series: DensitySeries[];
  xLabel?: string;
  yLabel?: string;
  showGrid?: boolean;
  showLegend?: boolean;
  bandwidth?: number;
  showReferenceLine?: boolean;
  referenceValue?: number;
  referenceLabel?: string;
}

const densityFormatter = createValueFormatter({ decimals: 4 });
const valueFormatter = createValueFormatter({ decimals: 3 });

export const DensityChart: React.FC<DensityChartProps> = ({
  series,
  xLabel = "Value",
  yLabel = "Density",
  width,
  height = 400,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Density chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
  showReferenceLine = false,
  referenceValue,
  referenceLabel = "Reference",
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedSeries, setFocusedSeries] = useState<string | null>(null);
  const [focusedPoint, setFocusedPoint] = useState<number | null>(null);

  // Flatten all data points for keyboard navigation
  const allPoints = useMemo(() => {
    const points: Array<{
      seriesId: string;
      pointIndex: number;
      x: number;
      y: number;
    }> = [];
    series.forEach((s, si) => {
      s.data.forEach((d, di) => {
        points.push({ seriesId: s.id, pointIndex: di, x: d.x, y: d.y });
      });
    });
    return points;
  }, [series]);

  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: allPoints.length,
    currentIndex: focusedPoint ?? -1,
    onIndexChange: (idx) => {
      setFocusedPoint(idx);
      if (idx >= 0 && idx < allPoints.length) {
        setFocusedSeries(allPoints[idx].seriesId);
      }
    },
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) onExport?.(format);
    },
    [onExport],
  );

  // Custom tooltip
  const CustomTooltip = useCallback(
    ({
      active,
      payload,
    }: {
      active?: boolean;
      payload?: Array<{
        payload: { x: number; y: number; seriesName: string };
      }>;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      const seriesItem = series.find((s) => s.name === item.seriesName);

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[200px]",
          )}
        >
          <p className="text-quanteon-text-primary font-medium mb-1">
            {item.seriesName}
            {seriesItem?.isTheoretical && (
              <span className="ml-1.5 px-1.5 py-0.5 text-xs bg-quanteon-primary/20 text-quanteon-primary rounded">
                Theoretical
              </span>
            )}
          </p>
          <div className="flex items-center gap-4 text-sm">
            <span className="text-quanteon-text-secondary">
              x:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.x)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              {yLabel}:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {densityFormatter(item.y)}
              </span>
            </span>
          </div>
        </motion.div>
      );
    },
    [series, yLabel],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Density",
        series.reduce((sum, s) => sum + s.data.length, 0),
        `${series.length} series (${series.filter((s) => s.isTheoretical).length} theoretical, ${series.filter((s) => !s.isTheoretical).length} empirical). X range: ${valueFormatter(Math.min(...series.flatMap((s) => s.data.map((d) => d.x))))} to ${valueFormatter(Math.max(...series.flatMap((s) => s.data.map((d) => d.x))))}.`,
      ),
    [series],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute domain from all series
  const allX = useMemo(
    () => series.flatMap((s) => s.data.map((d) => d.x)),
    [series],
  );
  const allY = useMemo(
    () => series.flatMap((s) => s.data.map((d) => d.y)),
    [series],
  );
  const xDomain = [Math.min(...allX), Math.max(...allX)] as [number, number];
  const yDomain = [0, Math.max(...allY) * 1.1] as [number, number];

  // Prepare chart data for ComposedChart (wide format)
  const chartData = useMemo(() => {
    const allXValues = new Set<number>();
    series.forEach((s) => s.data.forEach((d) => allXValues.add(d.x)));
    const sortedX = [...allXValues].sort((a, b) => a - b);

    return sortedX.map((x) => {
      const row: Record<string, number | string> = { x };
      series.forEach((s) => {
        const point = s.data.find((d) => d.x === x);
        row[s.id] = point?.y ?? 0;
      });
      return row;
    });
  }, [series]);

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "density-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Density Plot
          </h3>
          <div className="flex items-center gap-2 flex-wrap">
            {series.map((s) => (
              <label
                key={s.id}
                className="flex items-center gap-1.5 text-sm cursor-pointer"
                style={{ color: s.color || getSeriesColor(series.indexOf(s)) }}
              >
                <input
                  type="checkbox"
                  defaultChecked={true}
                  className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>{s.name}</span>
              </label>
            ))}
          </div>
        </div>
        <ExportButton chartRef={svgRef} filename="density" />
      </div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <ComposedChart data={chartData} margin={config.margin}>
              <defs>
                {series.map(
                  (s, i) =>
                    s.showArea && (
                      <linearGradient
                        key={`grad-${s.id}`}
                        id={`area-gradient-${s.id}`}
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop
                          offset="0%"
                          stopColor={s.color || getSeriesColor(i)}
                          stopOpacity={s.opacity ?? 0.3}
                        />
                        <stop
                          offset="100%"
                          stopColor={s.color || getSeriesColor(i)}
                          stopOpacity={0}
                        />
                      </linearGradient>
                    ),
                )}
              </defs>

              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={false}
                horizontal={showGrid}
              />
              <XAxis
                dataKey="x"
                type="number"
                domain={xDomain}
                tickFormatter={valueFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: xLabel,
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                domain={yDomain}
                tickFormatter={densityFormatter}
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
                  formatter={(value) => {
                    const s = series.find((s) => s.id === value);
                    return s?.name || value;
                  }}
                  iconType="line"
                />
              )}

              {showReferenceLine && referenceValue !== undefined && (
                <ReferenceLine
                  x={referenceValue}
                  stroke={QUANTEON_COLORS.warning}
                  strokeWidth={2}
                  strokeDasharray="5 5"
                  label={{
                    value: `${referenceLabel}: ${valueFormatter(referenceValue)}`,
                    position: "top",
                    fill: QUANTEON_COLORS.warning,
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

              {series.map((s, i) => {
                const color = s.color || getSeriesColor(i);
                const isFocused = focusedSeries === s.id;

                return (
                  <AnimatePresence key={s.id}>
                    {s.showArea && (
                      <Area
                        type="monotone"
                        dataKey={s.id}
                        stroke={color}
                        strokeWidth={0}
                        fill={`url(#area-gradient-${s.id})`}
                        opacity={isFocused ? 1 : 0.6}
                        animationDuration={animationDuration}
                        animationEasing={easeOutCubic}
                        isAnimationActive={true}
                      />
                    )}

                    <Line
                      type="monotone"
                      dataKey={s.id}
                      stroke={color}
                      strokeWidth={
                        isFocused ? (s.lineWidth ?? 2) + 1 : (s.lineWidth ?? 2)
                      }
                      strokeDasharray={
                        s.lineType === "dashed"
                          ? "6 4"
                          : s.lineType === "dotted"
                            ? "2 4"
                            : undefined
                      }
                      dot={false}
                      activeDot={{
                        r: isFocused ? 6 : 0,
                        fill: color,
                        stroke: QUANTEON_COLORS.bg,
                        strokeWidth: 2,
                      }}
                      animationDuration={animationDuration}
                      animationEasing={easeOutCubic}
                      isAnimationActive={true}
                      onMouseEnter={() => setFocusedSeries(s.id)}
                      onMouseLeave={() => setFocusedSeries(null)}
                    />
                  </AnimatePresence>
                );
              })}

              {/* Focused point indicator */}
              <AnimatePresence>
                {focusedPoint !== null && focusedPoint < allPoints.length && (
                  <motion.circle
                    key={`focus-${focusedPoint}`}
                    cx={allPoints[focusedPoint].x}
                    cy={allPoints[focusedPoint].y}
                    r={8}
                    fill="none"
                    stroke={QUANTEON_COLORS.highlight}
                    strokeWidth={2}
                    strokeDasharray="4 4"
                    initial={{ opacity: 0, r: 4 }}
                    animate={{ opacity: 1, r: 8 }}
                    exit={{ opacity: 0, r: 4 }}
                  />
                )}
              </AnimatePresence>
            </ComposedChart>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Series Legend with stats */}
      <div className="mt-4 flex flex-wrap gap-4 text-sm">
        {series.map((s, i) => {
          const color = s.color || getSeriesColor(i);
          const maxY = Math.max(...s.data.map((d) => d.y));
          const maxX = s.data[s.data.findIndex((d) => d.y === maxY)]?.x ?? 0;

          return (
            <div
              key={s.id}
              className={clsx(
                "flex items-center gap-2 px-3 py-2 rounded-lg bg-quanteon-bg-elevated border",
                "transition-colors duration-200",
                focusedSeries === s.id
                  ? "border-quanteon-highlight shadow-[0_0_0_1px_theme(colors.quanteon.highlight)]"
                  : "border-quanteon-border/50",
              )}
              onMouseEnter={() => setFocusedSeries(s.id)}
              onMouseLeave={() => setFocusedSeries(null)}
            >
              <div
                className="w-3 h-3 rounded-full"
                style={{ backgroundColor: color }}
              />
              <span className="text-quanteon-text-primary font-medium">
                {s.name}
              </span>
              {s.isTheoretical && (
                <span className="px-1.5 py-0.5 text-xs bg-quanteon-primary/20 text-quanteon-primary rounded">
                  Theoretical
                </span>
              )}
              <span className="text-quanteon-text-secondary text-xs font-mono">
                Peak: {valueFormatter(maxX)} ({densityFormatter(maxY)})
              </span>
            </div>
          );
        })}
      </div>
    </motion.div>
  );
};

export default DensityChart;
