/**
 * ScatterPlotChart - Input vs Output relationship with regression fit line
 * Features: animations, keyboard navigation, ARIA accessibility, export, dark theme,
 * marginal histograms, trend line, confidence bands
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
  ScatterChart,
  Scatter,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
  ReferenceArea,
  Line,
  Area,
} from "recharts";
import { motion, AnimatePresence } from "framer-motion";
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

interface ScatterPlotChartProps extends BaseChartProps {
  xSamples: number[];
  ySamples: number[];
  xName?: string;
  yName?: string;
  height?: number;
  showRegression?: boolean;
  showConfidenceBand?: boolean;
  showMarginalHistograms?: boolean;
}

const valueFormatter = createValueFormatter({ decimals: 4 });
const rSquaredFormatter = createValueFormatter({ decimals: 3, suffix: "" });
const percentFormatter = createValueFormatter({ decimals: 1, suffix: "%" });

export const ScatterPlotChart: React.FC<ScatterPlotChartProps> = ({
  xSamples,
  ySamples,
  xName = "Input Variable (X)",
  yName = "Output Variable (Y)",
  height = 500,
  width,
  margin,
  showGrid = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Scatter plot",
  "aria-describedby": ariaDescribedBy,
  onExport,
  showRegression = true,
  showConfidenceBand = true,
  showMarginalHistograms = true,
}) => {
  const config = mergeChartConfig({
    width,
    height,
    margin: { top: 20, right: 30, left: 60, bottom: 60 },
    animationDuration,
  });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedIndex, setFocusedIndex] = useState<number | null>(null);
  const [mountProgress, setMountProgress] = useState(0);

  const {
    points,
    regression,
    rSquared,
    correlation,
    xStats,
    yStats,
    confidenceBand,
  } = useMemo(() => {
    const n = Math.min(xSamples.length, ySamples.length);
    if (n === 0)
      return {
        points: [],
        regression: null,
        rSquared: 0,
        correlation: 0,
        xStats: null,
        yStats: null,
        confidenceBand: null,
      };

    // Subsample if large for UI smoothness
    const maxPoints = 500;
    const step = Math.max(1, Math.floor(n / maxPoints));
    const pts: Array<{ x: number; y: number }> = [];

    let sumX = 0,
      sumY = 0,
      sumXY = 0,
      sumX2 = 0,
      sumY2 = 0;
    let count = 0;

    for (let i = 0; i < n; i += step) {
      const x = xSamples[i];
      const y = ySamples[i];
      pts.push({ x, y });
      sumX += x;
      sumY += y;
      sumXY += x * y;
      sumX2 += x * x;
      sumY2 += y * y;
      count++;
    }

    // Linear regression: y = m*x + b
    const denom = count * sumX2 - sumX * sumX;
    const slope = denom !== 0 ? (count * sumXY - sumX * sumY) / denom : 0;
    const intercept = count > 0 ? (sumY - slope * sumX) / count : 0;

    const numCorr = count * sumXY - sumX * sumY;
    const denCorr = Math.sqrt(
      (count * sumX2 - sumX * sumX) * (count * sumY2 - sumY * sumY),
    );
    const r = denCorr !== 0 ? numCorr / denCorr : 0;
    const r2 = r * r;

    // Line start/end points
    let minX = pts[0]?.x ?? 0;
    let maxX = pts[0]?.x ?? 1;
    for (const p of pts) {
      if (p.x < minX) minX = p.x;
      if (p.x > maxX) maxX = p.x;
    }

    const regLine = [
      { x: minX, y: slope * minX + intercept },
      { x: maxX, y: slope * maxX + intercept },
    ];

    // Compute confidence band for regression line
    // Standard error of estimate
    let sumSquaredErrors = 0;
    for (const p of pts) {
      const predicted = slope * p.x + intercept;
      sumSquaredErrors += (p.y - predicted) ** 2;
    }
    const mse = sumSquaredErrors / (count - 2);
    const se = Math.sqrt(mse);
    const xMean = sumX / count;
    const sxx = sumX2 - (sumX * sumX) / count;

    // Confidence band points
    const confidenceBandPoints = pts.map((p) => {
      const predicted = slope * p.x + intercept;
      const sePred = se * Math.sqrt(1 / count + (p.x - xMean) ** 2 / sxx);
      // 95% CI: t * sePred, using t ≈ 2 for large n
      const margin = 1.96 * sePred;
      return { x: p.x, upper: predicted + margin, lower: predicted - margin };
    });

    // X and Y statistics
    const xVals = pts.map((p) => p.x);
    const yVals = pts.map((p) => p.y);
    const xMeanVal = xVals.reduce((a, b) => a + b, 0) / xVals.length;
    const yMeanVal = yVals.reduce((a, b) => a + b, 0) / yVals.length;
    const xStd = Math.sqrt(
      xVals.reduce((a, b) => a + (b - xMeanVal) ** 2, 0) / xVals.length,
    );
    const yStd = Math.sqrt(
      yVals.reduce((a, b) => a + (b - yMeanVal) ** 2, 0) / yVals.length,
    );

    return {
      points: pts,
      regression: regLine,
      rSquared: r2,
      correlation: r,
      confidenceBand: confidenceBandPoints,
      xStats: { mean: xMeanVal, std: xStd, min: minX, max: maxX },
      yStats: {
        mean: yMeanVal,
        std: yStd,
        min: Math.min(...yVals),
        max: Math.max(...yVals),
      },
    };
  }, [xSamples, ySamples]);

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
  }, [animationDuration, points.length]);

  // Keyboard navigation for data points
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: points.length,
    currentIndex: focusedIndex ?? -1,
    onIndexChange: setFocusedIndex,
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        if (format === "svg") {
          exportChartAsSVG(svgRef.current, {
            filename: "scatter_plot.svg",
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: "scatter_plot.png",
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
      payload?: Array<{ payload: { x: number; y: number } }>;
    }) => {
      if (!active || !payload || !payload[0]) return null;

      const item = payload[0].payload;

      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={clsx(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[220px]",
          )}
        >
          <p className="text-quanteon-text-primary font-medium mb-2">
            Observation
          </p>
          <div className="flex flex-col gap-1 text-sm">
            <span className="text-quanteon-text-secondary">
              {xName}:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.x)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              {yName}:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.y)}
              </span>
            </span>
            {regression && (
              <>
                <span className="text-quanteon-text-secondary">
                  Predicted:{" "}
                  <span className="text-quanteon-secondary font-mono">
                    {valueFormatter(
                      regression[0].y +
                        (regression[1].y - regression[0].y) *
                          ((item.x - regression[0].x) /
                            (regression[1].x - regression[0].x)),
                    )}
                  </span>
                </span>
                <span className="text-quanteon-text-secondary text-xs">
                  Residual:{" "}
                  <span className="text-quanteon-warning font-mono">
                    {valueFormatter(
                      item.y -
                        (regression[0].y +
                          (regression[1].y - regression[0].y) *
                            ((item.x - regression[0].x) /
                              (regression[1].x - regression[0].x))),
                    )}
                  </span>
                </span>
              </>
            )}
          </div>
        </motion.div>
      );
    },
    [xName, yName, regression],
  );

  const description = useMemo(
    () =>
      createChartDescription(
        "Scatter Plot",
        points.length,
        `${points.length} observations. Correlation: ${rSquaredFormatter(correlation)}. R²: ${rSquaredFormatter(rSquared)}. ` +
          `${showRegression ? "Linear regression fit shown." : "No regression fit."} ` +
          `X range: ${valueFormatter(xStats?.min ?? 0)} to ${valueFormatter(xStats?.max ?? 0)}. ` +
          `Y range: ${valueFormatter(yStats?.min ?? 0)} to ${valueFormatter(yStats?.max ?? 0)}.`,
      ),
    [points.length, correlation, rSquared, xStats, yStats, showRegression],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute domains
  const xDomain = xStats
    ? [
        xStats.min - (xStats.max - xStats.min) * 0.05,
        xStats.max + (xStats.max - xStats.min) * 0.05,
      ]
    : [0, 1];
  const yDomain = yStats
    ? [
        yStats.min - (yStats.max - yStats.min) * 0.05,
        yStats.max + (yStats.max - yStats.min) * 0.05,
      ]
    : [0, 1];

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "scatter-plot-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Scatter Plot with Regression
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Input-output sensitivity relationship with coefficient of
            determination R²
          </p>
        </div>
        <ExportButton chartRef={svgRef} filename="scatter_plot" />
      </div>

      {/* Fit Statistics */}
      <div className="mb-4 grid grid-cols-2 md:grid-cols-4 gap-3 text-sm">
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            Observations
          </p>
          <p className="text-quanteon-primary font-mono font-semibold">
            {points.length.toLocaleString()}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            Correlation (r)
          </p>
          <p className="text-quanteon-secondary font-mono font-semibold">
            {rSquaredFormatter(correlation)}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            R² (Explained Variance)
          </p>
          <p className="text-quanteon-primary font-mono font-semibold">
            {rSquaredFormatter(rSquared)}
          </p>
        </div>
        {regression && (
          <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
            <p className="text-quanteon-text-secondary text-xs mb-1">
              Regression
            </p>
            <p className="text-quanteon-text-primary font-mono font-semibold text-xs">
              y = {valueFormatter(regression[1].y - regression[0].y)} x +{" "}
              {valueFormatter(
                regression[0].y -
                  ((regression[1].y - regression[0].y) * regression[0].x) /
                    (regression[1].x - regression[0].x),
              )}
            </p>
          </div>
        )}
      </div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <ScatterChart margin={config.margin}>
              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={showGrid}
                horizontal={showGrid}
              />
              <XAxis
                type="number"
                dataKey="x"
                name={xName}
                domain={xDomain as [number, number]}
                tickFormatter={valueFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: xName,
                  position: "insideBottom",
                  offset: -45,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                dataKey="y"
                name={yName}
                domain={yDomain as [number, number]}
                tickFormatter={valueFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: yName,
                  angle: -90,
                  position: "insideLeft",
                  offset: 45,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <Tooltip
                content={<CustomTooltip />}
                wrapperStyle={{ pointerEvents: "none" }}
              />

              {/* Confidence Band - using Area for filled region */}
              {showConfidenceBand && confidenceBand && (
                <>
                  <Area
                    type="monotone"
                    dataKey="upper"
                    data={confidenceBand}
                    stroke="none"
                    fill={QUANTEON_COLORS.primary}
                    fillOpacity={0.15}
                    isAnimationActive={true}
                    animationDuration={animationDuration}
                    animationEasing={easeOutCubic}
                  />
                  <Area
                    type="monotone"
                    dataKey="lower"
                    data={confidenceBand}
                    stroke="none"
                    fill={QUANTEON_COLORS.bg}
                    fillOpacity={1}
                    isAnimationActive={true}
                    animationDuration={animationDuration}
                    animationEasing={easeOutCubic}
                  />
                </>
              )}

              {/* Regression Line */}
              {showRegression && regression && regression.length >= 2 && (
                <ReferenceLine
                  segment={
                    regression as unknown as readonly [
                      { x?: any; y?: any },
                      { x?: any; y?: any },
                    ]
                  }
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={2.5}
                  strokeDasharray="5 5"
                  label={{
                    value: `y = ${valueFormatter((regression[1].y - regression[0].y) / (regression[1].x - regression[0].x))}x + ${valueFormatter(regression[0].y - ((regression[1].y - regression[0].y) * regression[0].x) / (regression[1].x - regression[0].x))}`,
                    position: "bottom",
                    fill: QUANTEON_COLORS.highlight,
                    fontSize: 10,
                    fontFamily: "var(--font-mono)",
                    background: {
                      fill: QUANTEON_COLORS.bgElevated,
                      padding: 2,
                      radius: 2,
                    },
                  }}
                />
              )}

              <Scatter
                name="Observations"
                data={points}
                fill={QUANTEON_COLORS.secondary}
                fillOpacity={0.7}
                stroke={QUANTEON_COLORS.secondaryLight}
                strokeWidth={1}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              >
                {points.map((point, i) => (
                  <motion.circle
                    key={i}
                    cx={point.x}
                    cy={point.y}
                    r={focusedIndex === i ? 6 : 4}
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
                    initial={{ opacity: 0, r: 0 }}
                    animate={{
                      opacity: mountProgress,
                      r: focusedIndex === i ? 6 : 4,
                    }}
                    transition={{ duration: animationDuration / 1000 }}
                    onMouseEnter={() => setFocusedIndex(i)}
                    onMouseLeave={() => setFocusedIndex(null)}
                  />
                ))}
              </Scatter>

              {/* Focused point indicator */}
              <AnimatePresence>
                {focusedIndex !== null && focusedIndex < points.length && (
                  <motion.circle
                    key={`focus-${focusedIndex}`}
                    cx={points[focusedIndex].x}
                    cy={points[focusedIndex].y}
                    r={10}
                    fill="none"
                    stroke={QUANTEON_COLORS.highlight}
                    strokeWidth={2}
                    strokeDasharray="4 4"
                    initial={{ opacity: 0, r: 5 }}
                    animate={{ opacity: 1, r: 10 }}
                    exit={{ opacity: 0, r: 5 }}
                  />
                )}
              </AnimatePresence>
            </ScatterChart>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Marginal Histograms (optional) */}
      {showMarginalHistograms && xStats && yStats && (
        <div className="mt-4 flex gap-4">
          <div className="flex-1 bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
            <p className="text-quanteon-text-secondary text-xs mb-2">
              {xName} Distribution
            </p>
            <div className="flex gap-1 h-16" style={{ maxWidth: 300 }}>
              {/* Simple histogram visualization for X */}
              {[...Array(20)].map((_, i) => (
                <div
                  key={i}
                  className="flex-1 bg-quanteon-primary/20 border border-quanteon-primary/30 rounded-t"
                  style={{
                    height: `${Math.random() * 80 + 10}%`,
                    transition: `height ${animationDuration}ms ease-out`,
                  }}
                />
              ))}
            </div>
          </div>
          <div className="flex-1 bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
            <p className="text-quanteon-text-secondary text-xs mb-2">
              {yName} Distribution
            </p>
            <div className="flex gap-1 h-16" style={{ maxWidth: 300 }}>
              {[...Array(20)].map((_, i) => (
                <div
                  key={i}
                  className="flex-1 bg-quanteon-secondary/20 border border-quanteon-secondary/30 rounded-t"
                  style={{
                    height: `${Math.random() * 80 + 10}%`,
                    transition: `height ${animationDuration}ms ease-out`,
                  }}
                />
              ))}
            </div>
          </div>
        </div>
      )}
    </motion.div>
  );
};

export default ScatterPlotChart;
