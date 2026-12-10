/**
 * TornadoChart - Horizontal bar chart for sensitivity analysis
 * Features: animations, keyboard navigation, ARIA accessibility, export, dark theme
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
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
  Cell,
  Legend,
} from "recharts";
import { motion, AnimatePresence } from "framer-motion";
import type { TornadoPoint } from "../../types";
import {
  QUANTEON_COLORS,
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

interface TornadoChartProps extends BaseChartProps {
  data: TornadoPoint[];
  title?: string;
  height?: number;
  showBaseLine?: boolean;
  sortBy?: "impact" | "parameter" | "none";
}

const valueFormatter = createValueFormatter({ decimals: 4 });
const impactFormatter = createValueFormatter({ decimals: 4 });

export const TornadoChart: React.FC<TornadoChartProps> = ({
  data,
  title = "Sensitivity Tornado Chart",
  height = 400,
  width,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Tornado chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
  showBaseLine = true,
  sortBy = "impact",
}) => {
  const config = mergeChartConfig({
    width,
    height,
    margin: { top: 20, right: 30, left: 120, bottom: 20 },
    animationDuration,
  });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedIndex, setFocusedIndex] = useState<number | null>(null);
  const [mountProgress, setMountProgress] = useState(0);

  // Sort data
  const sortedData = useMemo(() => {
    const d = [...data];
    if (sortBy === "impact") {
      d.sort((a, b) => Math.abs(b.impact) - Math.abs(a.impact));
    } else if (sortBy === "parameter") {
      d.sort((a, b) => a.parameter.localeCompare(b.parameter));
    }
    return d;
  }, [data, sortBy]);

  const chartData = useMemo(
    () =>
      sortedData.map((d) => ({
        parameter: d.parameter,
        lowDelta: d.lowValue - d.baseValue,
        highDelta: d.highValue - d.baseValue,
        impact: d.impact,
        lowValue: d.lowValue,
        highValue: d.highValue,
        baseValue: d.baseValue,
      })),
    [sortedData],
  );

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

  // Keyboard navigation for bars
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: chartData.length,
    currentIndex: focusedIndex ?? -1,
    onIndexChange: setFocusedIndex,
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        if (format === "svg") {
          exportChartAsSVG(svgRef.current, {
            filename: "tornado_chart.svg",
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: "tornado_chart.png",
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
    }: {
      active?: boolean;
      payload?: Array<{
        value: number;
        name: string;
        payload: (typeof chartData)[0];
      }>;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;
      if (!item) return null;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[240px]",
          )}
        >
          <p className="text-quanteon-text-primary font-medium mb-2">
            {item.parameter}
          </p>
          <div className="flex flex-col gap-1 text-sm">
            <span className="text-quanteon-text-secondary">
              Base Value:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.baseValue)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Low Value:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.lowValue)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              High Value:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.highValue)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Low Δ:{" "}
              <span className="text-quanteon-error font-mono">
                {valueFormatter(item.lowDelta)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              High Δ:{" "}
              <span className="text-quanteon-secondary font-mono">
                {valueFormatter(item.highDelta)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Impact:{" "}
              <span className="text-quanteon-warning font-mono font-bold">
                {impactFormatter(item.impact)}
              </span>
            </span>
          </div>
        </motion.div>
      );
    },
    [],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Tornado Chart",
        chartData.length,
        `Sensitivity analysis for ${chartData.length} parameters. ` +
          `Sorted by ${sortBy === "impact" ? "impact magnitude" : "parameter name"}. ` +
          `Top parameter: ${chartData[0]?.parameter} (impact: ${impactFormatter(chartData[0]?.impact ?? 0)}). ` +
          `Shows effect of low/high perturbations from base value.`,
      ),
    [chartData.length, sortBy],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute max delta for domain
  const maxDelta = useMemo(() => {
    let max = 0;
    for (const d of chartData) {
      max = Math.max(max, Math.abs(d.lowDelta), Math.abs(d.highDelta));
    }
    return max * 1.15;
  }, [chartData]);

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "tornado-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Sensitivity Tornado Chart
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Parameter impact from low/high perturbations (sorted by{" "}
            {sortBy === "impact" ? "impact" : "name"})
          </p>
        </div>
        <ExportButton chartRef={svgRef} filename="tornado_chart" />
      </div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <BarChart data={chartData} layout="vertical" margin={config.margin}>
              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={showGrid}
                horizontal={false}
              />
              <XAxis
                type="number"
                domain={[-maxDelta, maxDelta] as [number, number]}
                tickFormatter={valueFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: "Delta from Base Value",
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="category"
                dataKey="parameter"
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                width={110}
              />
              <Tooltip
                content={<CustomTooltip />}
                wrapperStyle={{ pointerEvents: "none" }}
              />

              {showLegend && (
                <Legend
                  wrapperStyle={{ paddingTop: 20 }}
                  formatter={(value: string) =>
                    value === "lowDelta"
                      ? "Low Perturbation"
                      : "High Perturbation"
                  }
                  iconType="rect"
                />
              )}

              {/* Base line at zero */}
              {showBaseLine && (
                <ReferenceLine
                  x={0}
                  stroke={QUANTEON_COLORS.textMuted}
                  strokeWidth={1.5}
                  strokeDasharray="3 3"
                />
              )}

              {/* Low Delta Bars (negative direction) */}
              <Bar
                dataKey="lowDelta"
                name="Low Perturbation"
                fill={QUANTEON_COLORS.error}
                radius={[0, 4, 4, 0]}
                barSize={28}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              >
                {chartData.map((_, i) => (
                  <Cell
                    key={`low-${i}`}
                    fill={
                      focusedIndex === i
                        ? QUANTEON_COLORS.highlight
                        : QUANTEON_COLORS.error
                    }
                    stroke={
                      focusedIndex === i
                        ? QUANTEON_COLORS.highlightLight
                        : QUANTEON_COLORS.errorLight
                    }
                    strokeWidth={focusedIndex === i ? 2 : 1}
                    opacity={mountProgress}
                  />
                ))}
              </Bar>

              {/* High Delta Bars (positive direction) */}
              <Bar
                dataKey="highDelta"
                name="High Perturbation"
                fill={QUANTEON_COLORS.secondary}
                radius={[4, 0, 0, 4]}
                barSize={28}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              >
                {chartData.map((_, i) => (
                  <Cell
                    key={`high-${i}`}
                    fill={
                      focusedIndex === i
                        ? QUANTEON_COLORS.highlight
                        : QUANTEON_COLORS.secondary
                    }
                    stroke={
                      focusedIndex === i
                        ? QUANTEON_COLORS.highlightLight
                        : QUANTEON_COLORS.secondaryLight
                    }
                    strokeWidth={focusedIndex === i ? 2 : 1}
                    opacity={mountProgress}
                  />
                ))}
              </Bar>

              {/* Focused bar highlight */}
              <AnimatePresence>
                {focusedIndex !== null && focusedIndex < chartData.length && (
                  <motion.rect
                    key={`focus-${focusedIndex}`}
                    x={-maxDelta}
                    y={focusedIndex - 0.5}
                    width={maxDelta * 2}
                    height={1}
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
            </BarChart>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Impact Summary Table */}
      <div className="mt-4 overflow-x-auto">
        <table
          className="w-full text-sm text-left"
          role="table"
          aria-label="Sensitivity impact summary"
        >
          <thead>
            <tr className="border-b border-quanteon-border">
              <th className="pb-2 text-quanteon-text-secondary font-medium">
                Parameter
              </th>
              <th className="pb-2 text-quanteon-text-secondary font-medium text-right">
                Base
              </th>
              <th className="pb-2 text-quanteon-text-secondary font-medium text-right">
                Low Δ
              </th>
              <th className="pb-2 text-quanteon-text-secondary font-medium text-right">
                High Δ
              </th>
              <th className="pb-2 text-quanteon-text-secondary font-medium text-right">
                Impact
              </th>
            </tr>
          </thead>
          <tbody>
            {chartData.map((d, i) => (
              <tr
                key={i}
                className={clsx(
                  "border-b border-quanteon-border/50 transition-colors",
                  focusedIndex === i && "bg-quanteon-highlight/10",
                )}
                onMouseEnter={() => setFocusedIndex(i)}
                onMouseLeave={() => setFocusedIndex(null)}
              >
                <td className="py-2 text-quanteon-text-primary font-medium truncate max-w-[150px]">
                  {d.parameter}
                </td>
                <td className="py-2 text-quanteon-text-primary font-mono text-right">
                  {valueFormatter(d.baseValue)}
                </td>
                <td className="py-2 text-quanteon-error font-mono text-right">
                  {valueFormatter(d.lowDelta)}
                </td>
                <td className="py-2 text-quanteon-secondary font-mono text-right">
                  {valueFormatter(d.highDelta)}
                </td>
                <td className="py-2 text-quanteon-warning font-mono font-bold text-right">
                  {impactFormatter(d.impact)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </motion.div>
  );
};

export default TornadoChart;
