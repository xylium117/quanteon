/**
 * ConvergenceChart - Tracks evolution of running mean and Monte Carlo confidence bounds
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
  ComposedChart,
  Line,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
  ReferenceLine,
} from "recharts";
import { motion, AnimatePresence } from "framer-motion";
import type { ConvergenceData } from "../../types";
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

interface ConvergenceChartProps extends BaseChartProps {
  data: ConvergenceData;
  variableName?: string;
  theoreticalMean?: number;
  height?: number;
}

const valueFormatter = createValueFormatter({ decimals: 5 });
const iterationFormatter = createValueFormatter({
  decimals: 0,
  notation: "compact",
});

export const ConvergenceChart: React.FC<ConvergenceChartProps> = ({
  data,
  variableName = "Variable",
  theoreticalMean,
  height = 400,
  width,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Convergence chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedIndex, setFocusedIndex] = useState<number | null>(null);
  const [mountProgress, setMountProgress] = useState(0);

  const chartData = useMemo(() => {
    if (!data.iteration || data.iteration.length === 0) return [];
    return data.iteration.map((iter, i) => ({
      iteration: iter,
      runningMean: data.runningMean[i],
      lowerCI: data.confidenceLower[i],
      upperCI: data.confidenceUpper[i],
      bandWidth: data.confidenceUpper[i] - data.confidenceLower[i],
    }));
  }, [data]);

  const targetMean = theoreticalMean ?? data.theoreticalMean;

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

  // Keyboard navigation for data points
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
            filename: "convergence_chart.svg",
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: "convergence_chart.png",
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
        value: number;
        name: string;
        payload: (typeof chartData)[0];
      }>;
      label?: string;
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
            "min-w-[220px]",
          )}
        >
          <p className="text-quanteon-text-primary font-mono text-sm mb-2">
            Iteration: {iterationFormatter(item.iteration)}
          </p>
          <p className="text-quanteon-text-primary font-mono text-sm mb-1">
            Running Mean:{" "}
            <span className="font-semibold text-quanteon-primary">
              {valueFormatter(item.runningMean)}
            </span>
          </p>
          <p className="text-quanteon-text-secondary text-sm mb-1">
            95% CI: [{valueFormatter(item.lowerCI)},{" "}
            {valueFormatter(item.upperCI)}]
          </p>
          <p className="text-quanteon-text-secondary text-xs">
            Band Width: {valueFormatter(item.bandWidth)}
          </p>
        </motion.div>
      );
    },
    [],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Convergence",
        chartData.length,
        `Monte Carlo convergence for ${variableName}. ${chartData.length} iterations. ` +
          `Final mean: ${valueFormatter(chartData[chartData.length - 1]?.runningMean ?? 0)}. ` +
          (targetMean !== undefined
            ? `Theoretical mean: ${valueFormatter(targetMean)}. `
            : "") +
          `Error diminishes at O(1/√N).`,
      ),
    [chartData.length, variableName, targetMean],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute domain for focused point highlight
  const focusedPoint =
    focusedIndex !== null && focusedIndex < chartData.length
      ? chartData[focusedIndex]
      : null;

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "convergence-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Monte Carlo Convergence
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Law of Large Numbers demonstration — error diminishes at O(1/√N)
          </p>
        </div>
        <ExportButton chartRef={svgRef} filename="convergence" />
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
                dataKey="iteration"
                type="number"
                tickFormatter={iterationFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: "Iterations (N)",
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                tickFormatter={valueFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: `Running Mean of ${variableName}`,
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
                  formatter={(value) =>
                    value === "runningMean"
                      ? "Running Mean μ_N"
                      : value === "lowerCI"
                        ? "Lower 95% CI"
                        : "Upper 95% CI"
                  }
                  iconType="line"
                />
              )}

              {/* Theoretical Mean Reference Line */}
              {targetMean !== undefined && (
                <ReferenceLine
                  y={targetMean}
                  stroke={QUANTEON_COLORS.secondary}
                  strokeWidth={2}
                  strokeDasharray="5 5"
                  label={{
                    value: `Theoretical: ${valueFormatter(targetMean)}`,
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

              {/* Confidence Band - using two Areas to create filled region */}
              <Area
                type="monotone"
                dataKey="upperCI"
                stroke="none"
                fill={QUANTEON_COLORS.primary}
                fillOpacity={mountProgress * 0.15}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              />
              <Area
                type="monotone"
                dataKey="lowerCI"
                stroke="none"
                fill={QUANTEON_COLORS.bg}
                fillOpacity={1}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              />

              {/* Running Mean Line */}
              <Line
                type="monotone"
                dataKey="runningMean"
                stroke={QUANTEON_COLORS.primary}
                strokeWidth={2.5}
                dot={false}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
                name="runningMean"
              />

              {/* Focused point indicator */}
              <AnimatePresence>
                {focusedPoint && (
                  <motion.circle
                    key={`focus-${focusedIndex}`}
                    cx={focusedPoint.iteration}
                    cy={focusedPoint.runningMean}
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

      {/* Statistics Summary */}
      <div className="mt-4 grid grid-cols-2 md:grid-cols-4 gap-3 text-sm">
        {chartData.length > 0 && (
          <>
            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
              <p className="text-quanteon-text-secondary text-xs mb-1">
                Final Mean
              </p>
              <p className="text-quanteon-primary font-mono font-semibold">
                {valueFormatter(chartData[chartData.length - 1].runningMean)}
              </p>
            </div>
            <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
              <p className="text-quanteon-text-secondary text-xs mb-1">
                Final CI Width
              </p>
              <p className="text-quanteon-warning font-mono font-semibold">
                {valueFormatter(chartData[chartData.length - 1].bandWidth)}
              </p>
            </div>
            {targetMean !== undefined && (
              <>
                <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                  <p className="text-quanteon-text-secondary text-xs mb-1">
                    Theoretical Mean
                  </p>
                  <p className="text-quanteon-secondary font-mono font-semibold">
                    {valueFormatter(targetMean)}
                  </p>
                </div>
                <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
                  <p className="text-quanteon-text-secondary text-xs mb-1">
                    Error
                  </p>
                  <p className="text-quanteon-error font-mono font-semibold">
                    {valueFormatter(
                      Math.abs(
                        chartData[chartData.length - 1].runningMean -
                          targetMean,
                      ),
                    )}
                  </p>
                </div>
              </>
            )}
          </>
        )}
      </div>
    </motion.div>
  );
};

export default ConvergenceChart;
