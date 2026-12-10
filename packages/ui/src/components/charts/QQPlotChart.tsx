/**
 * QQPlotChart - Quantile-Quantile plot vs Standard Normal Theoretical Distribution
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
  ScatterChart,
  Scatter,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from "recharts";
import { motion, AnimatePresence } from "framer-motion";
import { normalQuantile } from "../../distributions/mathUtils";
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

interface QQPlotChartProps extends BaseChartProps {
  samples: number[];
  variableName?: string;
  height?: number;
  distribution?: "normal" | "uniform" | "exponential";
}

const valueFormatter = createValueFormatter({ decimals: 3 });
const quantileFormatter = createValueFormatter({ decimals: 4 });

export const QQPlotChart: React.FC<QQPlotChartProps> = ({
  samples,
  variableName = "Variable",
  height = 400,
  width,
  margin,
  showGrid = true,
  animationDuration = 600,
  className,
  "aria-label": ariaLabel = "Q-Q plot",
  "aria-describedby": ariaDescribedBy,
  onExport,
  distribution = "normal",
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [focusedPoint, setFocusedPoint] = useState<number | null>(null);
  const [mountProgress, setMountProgress] = useState(0);

  // Compute Q-Q pairs (subsample if large for SVG performance)
  const qqData = useMemo(() => {
    if (!samples || samples.length === 0) return [];

    const sorted = [...samples].sort((a, b) => a - b);
    const n = sorted.length;
    const numPoints = Math.min(n, 300);
    const step = n / numPoints;

    // Standardize samples to z-scores: (x - mean) / std
    const mean = sorted.reduce((sum, v) => sum + v, 0) / n;
    const variance =
      sorted.reduce((sum, v) => sum + (v - mean) ** 2, 0) / (n - 1);
    const std = Math.sqrt(variance) || 1;

    const points: Array<{
      theoretical: number;
      sample: number;
      rawSample: number;
      index: number;
    }> = [];

    for (let i = 0; i < numPoints; i++) {
      const idx = Math.min(n - 1, Math.floor(i * step));
      // Blom plotting position: p = (i - 3/8) / (n + 1/4)
      const p = (idx + 1 - 0.375) / (n + 0.25);
      let theoreticalZ: number;

      if (distribution === "normal") {
        theoreticalZ = normalQuantile(p);
      } else if (distribution === "uniform") {
        theoreticalZ = p * 2 - 1; // Uniform on [-1, 1]
      } else {
        // Exponential
        theoreticalZ = -Math.log(1 - p);
      }

      const sampleZ = (sorted[idx] - mean) / std;

      points.push({
        theoretical: Number(theoreticalZ.toFixed(3)),
        sample: Number(sampleZ.toFixed(3)),
        rawSample: Number(sorted[idx].toFixed(4)),
        index: idx,
      });
    }

    return points;
  }, [samples, distribution]);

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
  }, [animationDuration, qqData.length]);

  // Keyboard navigation for data points
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: qqData.length,
    currentIndex: focusedPoint ?? -1,
    onIndexChange: setFocusedPoint,
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        if (format === "svg") {
          exportChartAsSVG(svgRef.current, {
            filename: "qq_plot.svg",
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: "qq_plot.png",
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
      payload?: Array<{ payload: (typeof qqData)[0] }>;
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
          <p className="text-quanteon-text-primary font-medium mb-2">
            Q-Q Point
          </p>
          <div className="flex flex-col gap-1 text-sm">
            <span className="text-quanteon-text-secondary">
              Theoretical Z:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {quantileFormatter(item.theoretical)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Sample Z:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {quantileFormatter(item.sample)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary">
              Raw Value:{" "}
              <span className="text-quanteon-text-primary font-mono">
                {valueFormatter(item.rawSample)}
              </span>
            </span>
            <span className="text-quanteon-text-secondary text-xs">
              Deviation:{" "}
              <span className="text-quanteon-warning font-mono">
                {quantileFormatter(item.sample - item.theoretical)}
              </span>
            </span>
          </div>
        </motion.div>
      );
    },
    [],
  );

  // Compute statistics for description
  const stats = useMemo(() => {
    if (qqData.length === 0) return { maxDev: 0, rSquared: 0 };
    const theoretical = qqData.map((d) => d.theoretical);
    const sample = qqData.map((d) => d.sample);
    const meanT = theoretical.reduce((a, b) => a + b, 0) / theoretical.length;
    const meanS = sample.reduce((a, b) => a + b, 0) / sample.length;
    let num = 0,
      denT = 0,
      denS = 0;
    let maxDev = 0;
    for (let i = 0; i < theoretical.length; i++) {
      const dt = theoretical[i] - meanT;
      const ds = sample[i] - meanS;
      num += dt * ds;
      denT += dt * dt;
      denS += ds * ds;
      const dev = Math.abs(sample[i] - theoretical[i]);
      if (dev > maxDev) maxDev = dev;
    }
    const r = denT > 0 && denS > 0 ? num / Math.sqrt(denT * denS) : 0;
    return { maxDev, rSquared: r * r };
  }, [qqData]);

  const description = useMemo(
    () =>
      createChartDescription(
        "Q-Q Plot",
        qqData.length,
        `Quantile-Quantile plot for ${variableName} vs ${distribution} distribution. ${qqData.length} quantile points. ` +
          `Max deviation: ${quantileFormatter(stats.maxDev)}. R²: ${valueFormatter(stats.rSquared)}. ` +
          `Points near diagonal indicate good distributional fit.`,
      ),
    [qqData.length, variableName, distribution, stats.maxDev, stats.rSquared],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  // Compute domain
  const allValues = useMemo(
    () => [...qqData.map((d) => d.theoretical), ...qqData.map((d) => d.sample)],
    [qqData],
  );
  const minVal = Math.min(...allValues) - 0.5;
  const maxVal = Math.max(...allValues) + 0.5;
  const domain: [number, number] = [minVal, maxVal];

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "qq-plot-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Quantile-Quantile (Q-Q) Plot
          </h3>
          <p className="text-xs text-quanteon-text-secondary">
            Compares sample quantiles against {distribution} theoretical
            quantiles to detect fat tails and skewness
          </p>
        </div>
        <ExportButton chartRef={svgRef} filename="qq_plot" />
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
                dataKey="theoretical"
                name="Theoretical Quantile"
                domain={domain}
                tickFormatter={quantileFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: `Theoretical ${distribution.charAt(0).toUpperCase() + distribution.slice(1)} Quantiles`,
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                dataKey="sample"
                name="Sample Quantile"
                domain={domain}
                tickFormatter={quantileFormatter}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: "Standardized Sample Quantiles",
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

              {/* Reference diagonal 45-degree line */}
              <ReferenceLine
                segment={[
                  { x: domain[0], y: domain[0] },
                  { x: domain[1], y: domain[1] },
                ]}
                stroke={QUANTEON_COLORS.warning}
                strokeDasharray="5 5"
                strokeWidth={2}
                label={{
                  value: "Perfect Fit",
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

              <Scatter
                name="Quantiles"
                data={qqData}
                fill={QUANTEON_COLORS.primary}
                fillOpacity={0.8}
                stroke={QUANTEON_COLORS.primaryLight}
                strokeWidth={1}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
              >
                {qqData.map((point, i) => (
                  <motion.circle
                    key={i}
                    cx={point.theoretical}
                    cy={point.sample}
                    r={focusedPoint === i ? 6 : 4}
                    fill={
                      focusedPoint === i
                        ? QUANTEON_COLORS.highlight
                        : QUANTEON_COLORS.primary
                    }
                    stroke={
                      focusedPoint === i
                        ? QUANTEON_COLORS.highlightLight
                        : QUANTEON_COLORS.primaryLight
                    }
                    strokeWidth={focusedPoint === i ? 2 : 1}
                    initial={{ opacity: 0, r: 0 }}
                    animate={{
                      opacity: mountProgress,
                      r: focusedPoint === i ? 6 : 4,
                    }}
                    transition={{ duration: animationDuration / 1000 }}
                    onMouseEnter={() => setFocusedPoint(i)}
                    onMouseLeave={() => setFocusedPoint(null)}
                  />
                ))}
              </Scatter>

              {/* Focused point indicator */}
              <AnimatePresence>
                {focusedPoint !== null && focusedPoint < qqData.length && (
                  <motion.circle
                    key={`focus-${focusedPoint}`}
                    cx={qqData[focusedPoint].theoretical}
                    cy={qqData[focusedPoint].sample}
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

      {/* Fit Statistics */}
      <div className="mt-4 grid grid-cols-2 md:grid-cols-4 gap-3 text-sm">
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            Sample Size
          </p>
          <p className="text-quanteon-primary font-mono font-semibold">
            {samples.length.toLocaleString()}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            Max Deviation
          </p>
          <p className="text-quanteon-warning font-mono font-semibold">
            {quantileFormatter(stats.maxDev)}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            R² (Linearity)
          </p>
          <p className="text-quanteon-secondary font-mono font-semibold">
            {valueFormatter(stats.rSquared)}
          </p>
        </div>
        <div className="bg-quanteon-bg-elevated border border-quanteon-border/50 rounded-lg p-3">
          <p className="text-quanteon-text-secondary text-xs mb-1">
            Distribution
          </p>
          <p className="text-quanteon-text-primary font-mono font-semibold capitalize">
            {distribution}
          </p>
        </div>
      </div>
    </motion.div>
  );
};

export default QQPlotChart;
