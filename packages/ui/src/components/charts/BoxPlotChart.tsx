/**
 * BoxPlotChart - Box and whisker plot with median, quartiles, outliers
 * Features: multiple series, notched boxes, outlier points, mean markers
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
  calculateMean,
  calculateMedian,
  calculatePercentile,
  easeOutCubic,
} from "./chartUtils";
import { ExportButton } from "./ExportButton";
import clsx from "clsx";

export interface BoxPlotSeries {
  id: string;
  name: string;
  data: number[]; // raw data
  color?: string;
  showNotch?: boolean;
  showMean?: boolean;
  whiskerType?: "tukey" | "minmax" | "percentile";
  whiskerPercentile?: [number, number]; // e.g., [5, 95] for 5th/95th percentile
}

interface BoxPlotDataPoint {
  x: string | number;
  min: number;
  q1: number;
  median: number;
  q3: number;
  max: number;
  mean?: number;
  outliers?: number[];
  notched?: { lower: number; upper: number };
}

interface BoxPlotChartProps extends BaseChartProps {
  series: BoxPlotSeries[];
  xLabel?: string;
  yLabel?: string;
  showGrid?: boolean;
  showLegend?: boolean;
  showOutliers?: boolean;
  showMeanMarkers?: boolean;
  orientation?: "vertical" | "horizontal";
}

const boxFormatter = createValueFormatter({ decimals: 3 });

export const BoxPlotChart: React.FC<BoxPlotChartProps> = ({
  series,
  xLabel = "Category",
  yLabel = "Value",
  width,
  height = 400,
  margin,
  showGrid = true,
  showLegend = true,
  showOutliers = true,
  showMeanMarkers = true,
  orientation = "vertical",
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Box plot",
  "aria-describedby": ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedSeries, setFocusedSeries] = useState<string | null>(null);
  const [focusedPoint, setFocusedPoint] = useState<{
    seriesId: string;
    type: string;
    value: number;
  } | null>(null);

  // Compute box plot statistics for each series
  const boxData = useMemo(() => {
    return series
      .map((s) => {
        const sorted = [...s.data].sort((a, b) => a - b);
        const n = sorted.length;

        if (n === 0) return null;

        const q1 = calculatePercentile(sorted, 25);
        const median = calculatePercentile(sorted, 50);
        const q3 = calculatePercentile(sorted, 75);
        const iqr = q3 - q1;
        const mean = calculateMean(sorted);

        // Whiskers based on type
        let min: number,
          max: number,
          outliers: number[] = [];

        switch (s.whiskerType) {
          case "tukey": {
            const lowerFence = q1 - 1.5 * iqr;
            const upperFence = q3 + 1.5 * iqr;
            const inRange = sorted.filter(
              (v) => v >= lowerFence && v <= upperFence,
            );
            min = inRange[0] ?? q1;
            max = inRange[inRange.length - 1] ?? q3;
            outliers = sorted.filter((v) => v < lowerFence || v > upperFence);
            break;
          }
          case "minmax": {
            min = sorted[0];
            max = sorted[n - 1];
            break;
          }
          case "percentile": {
            const [lowP, highP] = s.whiskerPercentile ?? [5, 95];
            min = calculatePercentile(sorted, lowP);
            max = calculatePercentile(sorted, highP);
            outliers = sorted.filter((v) => v < min || v > max);
            break;
          }
          default: {
            const lowerFence = q1 - 1.5 * iqr;
            const upperFence = q3 + 1.5 * iqr;
            const inRange = sorted.filter(
              (v) => v >= lowerFence && v <= upperFence,
            );
            min = inRange[0] ?? q1;
            max = inRange[inRange.length - 1] ?? q3;
            outliers = sorted.filter((v) => v < lowerFence || v > upperFence);
          }
        }

        // Notch for median confidence interval (approximate)
        const notchLower = median - (1.57 * iqr) / Math.sqrt(n);
        const notchUpper = median + (1.57 * iqr) / Math.sqrt(n);

        return {
          series: s,
          boxData: {
            x: s.name,
            min,
            q1,
            median,
            q3,
            max,
            mean,
            outliers,
            notched: s.showNotch
              ? { lower: notchLower, upper: notchUpper }
              : undefined,
          } as BoxPlotDataPoint,
        };
      })
      .filter(Boolean);
  }, [series]);

  // Flatten outliers for tooltip
  const allOutliers = useMemo(() => {
    return boxData.flatMap((d) =>
      (d?.boxData.outliers ?? []).map((v) => ({
        seriesId: d!.series.id,
        value: v,
      })),
    );
  }, [boxData]);

  // Keyboard navigation for boxes
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: boxData.length,
    currentIndex: focusedSeries
      ? boxData.findIndex((d) => d?.series.id === focusedSeries)
      : -1,
    onIndexChange: (idx) => {
      if (idx >= 0 && idx < boxData.length && boxData[idx]) {
        setFocusedSeries(boxData[idx]!.series.id);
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
      payload?: Array<{ payload: BoxPlotDataPoint }>;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      const seriesItem = series.find((s) => s.name === item.x);

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[200px]",
          )}
        >
          <p className="text-quanteon-text-primary font-medium mb-2">
            {item.x as string}
          </p>
          <div className="flex flex-col gap-1 text-sm">
            <span className="text-quanteon-text-secondary">
              Min:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {boxFormatter(item.min)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Q1:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {boxFormatter(item.q1)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Median:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {boxFormatter(item.median)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Q3:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {boxFormatter(item.q3)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Max:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {boxFormatter(item.max)}
              </span>
            </span>
            {item.mean !== undefined && (
              <span className="text-quanteon-text-secondary">
                Mean:{" "}
                <span className="text-quanteon-secondary font-mono">
                  {boxFormatter(item.mean)}
                </span>
              </span>
            )}
            {item.outliers && item.outliers.length > 0 && (
              <span className="text-quanteon-warning text-xs">
                {item.outliers.length} outlier
                {item.outliers.length > 1 ? "s" : ""}
              </span>
            )}
          </div>
        </motion.div>
      );
    },
    [series],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Box Plot",
        boxData.length,
        `${series.length} series with ${boxData.reduce((sum, d) => sum + (d?.boxData.outliers?.length ?? 0), 0)} total outliers.`,
      ),
    [series.length, boxData],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Prepare data for Recharts BoxPlot
  const chartData = useMemo(
    () => boxData.map((d) => d?.boxData).filter(Boolean) as BoxPlotDataPoint[],
    [boxData],
  );

  // Compute domain
  const allValues = useMemo(
    () =>
      boxData
        .flatMap((d) => [
          d?.boxData.min ?? 0,
          d?.boxData.max ?? 0,
          d?.boxData.mean ?? 0,
          ...(d?.boxData.outliers ?? []),
        ])
        .filter(Boolean),
    [boxData],
  );
  const yMin = Math.min(...allValues);
  const yMax = Math.max(...allValues);
  const yPadding = (yMax - yMin) * 0.1;
  const yDomain = [yMin - yPadding, yMax + yPadding] as [number, number];

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "box-plot-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">Box Plot</h3>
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
            {showOutliers && (
              <label className="flex items-center gap-1.5 text-sm cursor-pointer text-quanteon-warning">
                <input
                  type="checkbox"
                  defaultChecked={true}
                  className="w-4 h-4 accent-quanteon-warning rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Outliers</span>
              </label>
            )}
            {showMeanMarkers && (
              <label className="flex items-center gap-1.5 text-sm cursor-pointer text-quanteon-secondary">
                <input
                  type="checkbox"
                  defaultChecked={true}
                  className="w-4 h-4 accent-quanteon-secondary rounded border-quanteon-border bg-quanteon-bg"
                />
                <span>Mean</span>
              </label>
            )}
          </div>
        </div>
        <ExportButton containerRef={containerRef} filename="boxplot" />
      </div>

      <div
        className="relative w-full"
        style={{ height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
          <ComposedChart data={chartData} margin={config.margin}>
            <CartesianGrid
              strokeDasharray="3 3"
              stroke={QUANTEON_COLORS.border}
              vertical={false}
              horizontal={showGrid}
            />
            <XAxis
              type="category"
              dataKey="x"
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
              tickFormatter={boxFormatter}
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
                iconType="rect"
              />
            )}

            <Bar
              dataKey="median"
              name="Distribution (IQR)"
              fill={QUANTEON_COLORS.primary}
              background={{ fill: "transparent" }}
              isAnimationActive={false}
              shape={(props: any) => {
                const { x, width: barW, index, payload, background } = props;
                if (!payload || !background) return <g />;
                const [yMin, yMax] = yDomain;
                const span = yMax - yMin || 1;
                const toY = (val: number) =>
                  background.y + ((yMax - val) / span) * background.height;

                const seriesItem = series[index];
                const color = seriesItem?.color || getSeriesColor(index);
                const isFocused = focusedSeries === seriesItem?.id;

                const cx = x + barW / 2;
                const boxW = Math.min(Math.max(barW * 0.55, 22), 56);
                const halfW = boxW / 2;

                const yMinPx = toY(payload.min);
                const yQ1Px = toY(payload.q1);
                const yMedPx = toY(payload.median);
                const yQ3Px = toY(payload.q3);
                const yMaxPx = toY(payload.max);
                const yMeanPx =
                  payload.mean !== undefined ? toY(payload.mean) : undefined;

                return (
                  <g
                    onMouseEnter={() =>
                      seriesItem && setFocusedSeries(seriesItem.id)
                    }
                    onMouseLeave={() => setFocusedSeries(null)}
                  >
                    <line
                      x1={cx}
                      x2={cx}
                      y1={yMinPx}
                      y2={yMaxPx}
                      stroke={color}
                      strokeWidth={isFocused ? 2.2 : 1.5}
                      strokeOpacity={0.85}
                    />
                    <line
                      x1={cx - halfW * 0.6}
                      x2={cx + halfW * 0.6}
                      y1={yMinPx}
                      y2={yMinPx}
                      stroke={color}
                      strokeWidth={1.5}
                    />
                    <line
                      x1={cx - halfW * 0.6}
                      x2={cx + halfW * 0.6}
                      y1={yMaxPx}
                      y2={yMaxPx}
                      stroke={color}
                      strokeWidth={1.5}
                    />
                    <rect
                      x={cx - halfW}
                      y={Math.min(yQ3Px, yQ1Px)}
                      width={boxW}
                      height={Math.max(Math.abs(yQ1Px - yQ3Px), 2)}
                      rx={4}
                      fill={color}
                      fillOpacity={isFocused ? 0.42 : 0.25}
                      stroke={color}
                      strokeWidth={isFocused ? 2.5 : 1.75}
                    />
                    <line
                      x1={cx - halfW}
                      x2={cx + halfW}
                      y1={yMedPx}
                      y2={yMedPx}
                      stroke={QUANTEON_COLORS.highlight}
                      strokeWidth={2.5}
                    />
                    {showMeanMarkers && yMeanPx !== undefined && (
                      <line
                        x1={cx - halfW * 0.8}
                        x2={cx + halfW * 0.8}
                        y1={yMeanPx}
                        y2={yMeanPx}
                        stroke={QUANTEON_COLORS.secondary}
                        strokeWidth={2}
                        strokeDasharray="4 3"
                      />
                    )}
                    {showOutliers &&
                      Array.isArray(payload.outliers) &&
                      payload.outliers.map((outlier: number, oi: number) => (
                        <circle
                          key={oi}
                          cx={cx}
                          cy={toY(outlier)}
                          r={3.5}
                          fill={QUANTEON_COLORS.warning}
                          fillOpacity={0.85}
                          stroke={QUANTEON_COLORS.bg}
                          strokeWidth={1}
                        />
                      ))}
                  </g>
                );
              }}
            />
          </ComposedChart>
        </ResponsiveContainer>
      </div>

      {/* Summary Statistics */}
      <div className="mt-4 grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-3 text-sm">
        {boxData.map((d) => {
          if (!d) return null;
          const box = d.boxData;
          const color =
            d.series.color || getSeriesColor(series.indexOf(d.series));

          return (
            <div
              key={d.series.id}
              className={clsx(
                "bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3",
                focusedSeries === d.series.id && "border-quanteon-highlight",
              )}
              onMouseEnter={() => setFocusedSeries(d.series.id)}
              onMouseLeave={() => setFocusedSeries(null)}
            >
              <div className="flex items-center gap-2 mb-2">
                <div
                  className="w-3 h-3 rounded-full"
                  style={{ backgroundColor: color }}
                />
                <span className="text-quanteon-text-primary font-medium truncate">
                  {d.series.name}
                </span>
              </div>
              <div className="grid grid-cols-2 gap-1 text-xs">
                <span className="text-quanteon-text-secondary">Median</span>
                <span className="text-quanteon-text-primary font-mono text-right">
                  {boxFormatter(box.median)}
                </span>
                <span className="text-quanteon-text-secondary">Mean</span>
                <span className="text-quanteon-secondary font-mono text-right">
                  {box.mean !== undefined ? boxFormatter(box.mean) : "—"}
                </span>
                <span className="text-quanteon-text-secondary">IQR</span>
                <span className="text-quanteon-text-primary font-mono text-right">
                  {boxFormatter(box.q3 - box.q1)}
                </span>
                <span className="text-quanteon-text-secondary">Outliers</span>
                <span className="text-quanteon-warning font-mono text-right">
                  {box.outliers?.length ?? 0}
                </span>
              </div>
            </div>
          );
        })}
      </div>
    </motion.div>
  );
};

export default BoxPlotChart;
