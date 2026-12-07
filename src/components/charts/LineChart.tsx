/**
 * LineChart - Multi-series scientific line chart with brush/zoom
 * Features: animations, keyboard navigation, ARIA accessibility, export, dark theme,
 * interpolation modes, brush/zoom, confidence bands, interactive tooltips
 */

import React, {
  useMemo,
  useRef,
  useCallback,
  useState,
  useEffect,
} from "react";
import {
  ResponsiveContainer,
  LineChart as RechartsLineChart,
  Line,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
  Brush,
  ReferenceLine,
  ReferenceArea,
} from "recharts";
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
  exportChartAsSVG,
  exportChartAsPNG,
  easeOutCubic,
} from "./chartUtils";
import { ExportButton } from "./ExportButton";
import clsx from "clsx";

export interface LineSeries {
  id?: string;
  key: string;
  name: string;
  data: Array<{ x: number; y: number }>;
  color?: string;
  lineType?: "solid" | "dashed" | "dotted";
  lineWidth?: number;
  showPoints?: boolean;
  pointSize?: number;
  interpolation?:
    "linear" | "monotone" | "natural" | "step" | "stepBefore" | "stepAfter";
  showConfidence?: boolean;
  confidenceData?: Array<{ x: number; upper: number; lower: number }>;
}

interface LineChartProps extends BaseChartProps {
  series: LineSeries[];
  xLabel?: string;
  yLabel?: string;
  title?: string;
  height?: number;
  showBrush?: boolean;
  brushHeight?: number;
  xDomain?: [number, number];
  yDomain?: [number, number];
  showReferenceLine?: boolean;
  referenceValue?: number;
  referenceLabel?: string;
}

const valueFormatter = createValueFormatter({ decimals: 4 });

export const LineChart: React.FC<LineChartProps> = ({
  series,
  xLabel = "X",
  yLabel = "Y",
  title = "Line Chart",
  height = 400,
  width,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Line chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
  showBrush = false,
  brushHeight = 30,
  xDomain,
  yDomain,
  showReferenceLine = false,
  referenceValue,
  referenceLabel = "Reference",
}) => {
  const config = mergeChartConfig({
    width,
    height,
    margin: { top: 20, right: 30, left: 60, bottom: showBrush ? 60 : 50 },
    animationDuration,
  });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedSeries, setFocusedSeries] = useState<string | null>(null);
  const [focusedPoint, setFocusedPoint] = useState<{
    seriesId: string;
    pointIndex: number;
    x: number;
    y: number;
  } | null>(null);
  const [mountProgress, setMountProgress] = useState(0);
  const [brushRange, setBrushRange] = useState<[number, number] | null>(null);

  // Prepare data for Recharts (wide format)
  const chartData = useMemo(() => {
    // Get all unique x values
    const allX = new Set<number>();
    series.forEach((s) => s.data.forEach((d) => allX.add(d.x)));
    const sortedX = [...allX].sort((a, b) => a - b);

    // Create rows for each x
    return sortedX.map((x) => {
      const row: Record<string, number | string> = { x };
      series.forEach((s) => {
        const point = s.data.find((d) => d.x === x);
        row[s.key] = point?.y ?? 0;
        if (s.showConfidence && s.confidenceData) {
          const confPoint = s.confidenceData.find((d) => d.x === x);
          if (confPoint) {
            row[`${s.key}_upper`] = confPoint.upper;
            row[`${s.key}_lower`] = confPoint.lower;
          }
        }
      });
      return row;
    });
  }, [series]);

  // Flatten all points for keyboard navigation
  const allPoints = useMemo(() => {
    const points: Array<{
      seriesId: string;
      pointIndex: number;
      x: number;
      y: number;
    }> = [];
    series.forEach((s, si) => {
      s.data.forEach((d, di) => {
        points.push({
          seriesId: s.id ?? s.key,
          pointIndex: di,
          x: d.x,
          y: d.y,
        });
      });
    });
    return points;
  }, [series]);

  // Animation on mount
  useEffect(() => {
    const duration = animationDuration;
    const start = performance.now();
    const animate = (now: number) => {
      const progress = Math.min((now - start) / duration, 1);
      setMountProgress(progress);
      if (progress < 1) requestAnimationFrame(animate);
    };
    requestAnimationFrame(animate);
  }, [animationDuration, chartData.length]);

  // Keyboard navigation
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: allPoints.length,
    currentIndex: focusedPoint
      ? allPoints.findIndex(
          (p) =>
            p.seriesId === focusedPoint.seriesId &&
            p.pointIndex === focusedPoint.pointIndex,
        )
      : -1,
    onIndexChange: (idx) => {
      if (idx >= 0 && idx < allPoints.length) {
        const p = allPoints[idx];
        setFocusedPoint(p);
        setFocusedSeries(p.seriesId);
      }
    },
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        if (format === "svg") {
          exportChartAsSVG(svgRef.current, {
            filename: "line_chart.svg",
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: "line_chart.png",
            format: "png",
          });
        }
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
        value: number | null;
        name: string;
        payload: Record<string, number | string>;
      }>;
      label?: string;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const validPayload = payload.filter(
        (p) => p.value !== null && p.value !== undefined,
      );
      if (validPayload.length === 0) return null;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[220px]",
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm mb-2">
            {xLabel}: {valueFormatter(Number(label))}
          </p>
          <div className="flex flex-col gap-1">
            {validPayload.map((item, i) => {
              const seriesItem = series.find((s) => s.key === item.name);
              const color = seriesItem?.color || getSeriesColor(i);
              return (
                <div key={i} className="flex items-center gap-2">
                  <div
                    className="w-3 h-3 rounded-full"
                    style={{ backgroundColor: color }}
                  />
                  <span className="text-quanteon-text-secondary">
                    {seriesItem?.name || item.name}
                  </span>
                  <span className="text-quanteon-text-primary font-mono font-semibold ml-auto">
                    {valueFormatter(item.value as number)}
                  </span>
                </div>
              );
            })}
          </div>
        </motion.div>
      );
    },
    [series, xLabel],
  );

  // Compute statistics for description
  const stats = useMemo(() => {
    let totalPoints = 0;
    let minX = Infinity,
      maxX = -Infinity;
    let minY = Infinity,
      maxY = -Infinity;
    series.forEach((s) => {
      totalPoints += s.data.length;
      s.data.forEach((d) => {
        minX = Math.min(minX, d.x);
        maxX = Math.max(maxX, d.x);
        minY = Math.min(minY, d.y);
        maxY = Math.max(maxY, d.y);
      });
    });
    return { totalPoints, minX, maxX, minY, maxY };
  }, [series]);

  const description = useMemo(
    () =>
      createChartDescription(
        "Line Chart",
        stats.totalPoints,
        `${series.length} series. X range: ${valueFormatter(stats.minX)} to ${valueFormatter(stats.maxX)}. ` +
          `Y range: ${valueFormatter(stats.minY)} to ${valueFormatter(stats.maxY)}. ` +
          `${showBrush ? "Brush/zoom enabled. " : ""}${showReferenceLine && referenceValue !== undefined ? `Reference line at ${valueFormatter(referenceValue)}. ` : ""}`,
      ),
    [series.length, stats, showBrush, showReferenceLine, referenceValue],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute domains
  const allX = useMemo(
    () => series.flatMap((s) => s.data.map((d) => d.x)),
    [series],
  );
  const allY = useMemo(
    () => series.flatMap((s) => s.data.map((d) => d.y)),
    [series],
  );
  const computedXDomain =
    xDomain ?? ([Math.min(...allX), Math.max(...allX)] as [number, number]);
  const computedYDomain =
    yDomain ??
    ([Math.min(...allY) * 0.95, Math.max(...allY) * 1.05] as [number, number]);

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "line-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">{title}</h3>
          <span className="text-xs text-quanteon-text-secondary">
            {series.length} series
          </span>
        </div>
        <ExportButton chartRef={svgRef} filename="line_chart" />
      </div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <RechartsLineChart data={chartData} margin={config.margin}>
              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={showGrid}
                horizontal={showGrid}
              />
              <XAxis
                dataKey="x"
                type="number"
                domain={computedXDomain}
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
                domain={computedYDomain}
                tickFormatter={valueFormatter}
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
                    const s = series.find((s) => s.key === value);
                    return s?.name || value;
                  }}
                  iconType="line"
                />
              )}

              {/* Reference Line */}
              {showReferenceLine && referenceValue !== undefined && (
                <ReferenceLine
                  y={referenceValue}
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
                const isFocused = focusedSeries === s.key;
                const interpolation = s.interpolation ?? "monotone";

                // Prepare confidence band data for Area component
                const confidenceBandData = useMemo(() => {
                  if (
                    !s.showConfidence ||
                    !s.confidenceData ||
                    s.confidenceData.length === 0
                  )
                    return [];
                  return s.confidenceData.map((d) => ({
                    x: d.x,
                    upper: d.upper,
                    lower: d.lower,
                  }));
                }, [s.confidenceData, s.showConfidence]);

                return (
                  <AnimatePresence key={s.key}>
                    {/* Confidence Band - using Area component with upper/lower data */}
                    {s.showConfidence &&
                      s.confidenceData &&
                      s.confidenceData.length > 0 && (
                        <Area
                          key={`conf-${s.key}`}
                          type="monotone"
                          dataKey="upper"
                          data={confidenceBandData}
                          name={`${s.name} Confidence`}
                          stroke="none"
                          fill={color}
                          fillOpacity={isFocused ? 0.2 : 0.1}
                          isAnimationActive={true}
                          animationDuration={animationDuration}
                          animationEasing={easeOutCubic}
                        />
                      )}

                    {/* Line */}
                    <Line
                      type={interpolation}
                      dataKey={s.key}
                      name={s.name}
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
                      dot={s.showPoints}
                      activeDot={{
                        r: isFocused || s.showPoints ? 5 : 0,
                        fill: color,
                        stroke: QUANTEON_COLORS.bg,
                        strokeWidth: 2,
                      }}
                      isAnimationActive={true}
                      animationDuration={animationDuration}
                      animationEasing={easeOutCubic}
                      onMouseEnter={() => setFocusedSeries(s.key)}
                      onMouseLeave={() => setFocusedSeries(null)}
                    />

                    {/* Focused point indicator */}
                    {focusedPoint &&
                      focusedPoint.seriesId === s.key &&
                      focusedPoint.pointIndex < s.data.length && (
                        <motion.circle
                          key={`focus-${s.key}-${focusedPoint.pointIndex}`}
                          cx={s.data[focusedPoint.pointIndex].x}
                          cy={s.data[focusedPoint.pointIndex].y}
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
                );
              })}

              {/* Brush for zoom */}
              {showBrush && (
                <Brush
                  dataKey="x"
                  height={brushHeight}
                  stroke={QUANTEON_COLORS.primary}
                  fill={QUANTEON_COLORS.primary}
                  fillOpacity={0.1}
                  startIndex={
                    brushRange
                      ? chartData.findIndex((d) => Number(d.x) >= brushRange[0])
                      : 0
                  }
                  endIndex={
                    brushRange
                      ? chartData.findIndex((d) => Number(d.x) >= brushRange[1])
                      : chartData.length - 1
                  }
                  onChange={(range) => {
                    if (
                      range.startIndex !== undefined &&
                      range.endIndex !== undefined
                    ) {
                      setBrushRange([
                        Number(chartData[range.startIndex].x),
                        Number(chartData[range.endIndex].x),
                      ]);
                    }
                  }}
                />
              )}
            </RechartsLineChart>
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
              key={s.key}
              className={clsx(
                "flex items-center gap-2 px-3 py-2 rounded-lg bg-quanteon-bg-elevated border",
                "transition-colors duration-200",
                focusedSeries === s.key
                  ? "border-quanteon-highlight shadow-[0_0_0_1px_theme(colors.quanteon.highlight)]"
                  : "border-quanteon-border/50",
              )}
              onMouseEnter={() => setFocusedSeries(s.key)}
              onMouseLeave={() => setFocusedSeries(null)}
            >
              <div
                className="w-3 h-3 rounded-full"
                style={{ backgroundColor: color }}
              />
              <span className="text-quanteon-text-primary font-medium">
                {s.name}
              </span>
              <span className="text-quanteon-text-secondary text-xs font-mono">
                Max: {valueFormatter(maxX)} ({valueFormatter(maxY)})
              </span>
            </div>
          );
        })}
      </div>

      {brushRange && (
        <div className="mt-2 text-xs text-quanteon-text-secondary">
          Zoomed: {valueFormatter(brushRange[0])} —{" "}
          {valueFormatter(brushRange[1])}
        </div>
      )}
    </motion.div>
  );
};

export default LineChart;
