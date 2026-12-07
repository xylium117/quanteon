/**
 * CDFChart - Cumulative Distribution Function (Empirical vs Theoretical)
 * Supports interactive probability query: P(X <= x) and quantile lookups.
 * Features: animations, keyboard navigation, ARIA accessibility, export
 */

import React, {
  useMemo,
  useState,
  useRef,
  useCallback,
  useEffect,
} from "react";
import {
  ResponsiveContainer,
  LineChart,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
  ReferenceLine,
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
import clsx from "clsx";

export interface CDFPoint {
  x: number;
  empirical: number;
  theoretical?: number;
}

interface CDFChartProps extends BaseChartProps {
  data: CDFPoint[];
  empiricalLabel?: string;
  theoreticalLabel?: string;
  xLabel?: string;
  height?: number;
  showTheoretical?: boolean;
  quantileMarkers?: number[];
}

const probFormatter = createValueFormatter({ decimals: 2, suffix: "%" });
const valueFormatter = createValueFormatter({ decimals: 3 });

export const CDFChart: React.FC<CDFChartProps> = ({
  data,
  empiricalLabel = "Empirical CDF",
  theoreticalLabel = "Theoretical CDF",
  xLabel = "Value (x)",
  height = 400,
  width,
  margin,
  showGrid = true,
  showLegend = true,
  animationDuration = 500,
  className,
  "aria-label": ariaLabel = "Cumulative Distribution Function chart",
  "aria-describedby": ariaDescribedBy,
  onExport,
  showTheoretical = true,
  quantileMarkers = [0.05, 0.25, 0.5, 0.75, 0.95],
}) => {
  const config = mergeChartConfig({ width, height, margin, animationDuration });
  const containerRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const { width: containerWidth } = useContainerSize(containerRef);
  const [queryValue, setQueryValue] = useState<number | null>(null);
  const [focusedQuantile, setFocusedQuantile] = useState<number | null>(null);

  const minX = data.length > 0 ? data[0].x : 0;
  const maxX = data.length > 0 ? data[data.length - 1].x : 1;

  const activeQuery = queryValue ?? (minX + maxX) / 2;

  // Find empirical probability for current query
  const queriedProb = useMemo(() => {
    if (data.length === 0) return 0;
    for (let i = 0; i < data.length; i++) {
      if (data[i].x >= activeQuery) {
        return data[i].empirical;
      }
    }
    return 1;
  }, [data, activeQuery]);

  // Keyboard navigation for quantile markers
  const { onKeyDown } = useKeyboardNavigation({
    dataPoints: quantileMarkers.length,
    currentIndex: focusedQuantile ?? -1,
    onIndexChange: setFocusedQuantile,
  });

  const handleExport = useCallback(
    (format: "png" | "svg") => {
      if (svgRef.current) {
        if (format === "svg") {
          exportChartAsSVG(svgRef.current, {
            filename: `${onExport ? "cdf" : "cdf_chart"}.svg`,
            format: "svg",
          });
        } else {
          exportChartAsPNG(svgRef.current, {
            filename: `${onExport ? "cdf" : "cdf_chart"}.png`,
            format: "png",
          });
        }
        onExport?.(format);
      }
    },
    [onExport],
  );

  // Compute quantile positions for markers
  const quantilePositions = useMemo(() => {
    return quantileMarkers.map((q) => {
      const point = data.find((d) => d.empirical >= q);
      return { quantile: q, x: point?.x ?? 0, y: q };
    });
  }, [data, quantileMarkers]);

  const description = useMemo(
    () =>
      createChartDescription(
        "CDF",
        data.length,
        `Empirical CDF with ${showTheoretical && data[0]?.theoretical !== undefined ? "theoretical comparison" : "no theoretical overlay"}. ` +
          `X range: ${valueFormatter(minX)} to ${valueFormatter(maxX)}. ` +
          `Query at x=${valueFormatter(activeQuery)} gives P(X≤x)=${probFormatter(queriedProb * 100)}.`,
      ),
    [data.length, showTheoretical, minX, maxX, activeQuery, queriedProb],
  );

  const chartWidth = width ?? containerWidth ?? config.width;

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      className={clsx("w-full", className)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      {...createChartAriaProps(ariaLabel, description, "cdf-chart")}
    >
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-4">
          <h3 className="text-quanteon-text-primary font-semibold">
            Cumulative Distribution Function
          </h3>
          <div className="flex items-center gap-2 flex-wrap">
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={showTheoretical}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-primary rounded border-quanteon-border bg-quanteon-bg"
              />
              Theoretical
            </label>
            <label className="flex items-center gap-1.5 text-sm text-quanteon-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={quantileMarkers.length > 0}
                onChange={(e) => {}}
                className="w-4 h-4 accent-quanteon-highlight rounded border-quanteon-border bg-quanteon-bg"
              />
              Quantiles
            </label>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary hover:border-quanteon-primary/50 transition-colors focus:outline-none focus:ring-2 focus:ring-quanteon-primary text-sm font-medium"
            onClick={() => handleExport("svg")}
            aria-label="Export as SVG"
          >
            <svg
              className="w-4 h-4"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
              aria-hidden="true"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.5}
                d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
              />
            </svg>
            <span>SVG</span>
          </button>
          <button
            type="button"
            className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary hover:border-quanteon-primary/50 transition-colors focus:outline-none focus:ring-2 focus:ring-quanteon-primary text-sm font-medium"
            onClick={() => handleExport("png")}
            aria-label="Export as PNG"
          >
            <svg
              className="w-4 h-4"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
              aria-hidden="true"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.5}
                d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
              />
            </svg>
            <span>PNG</span>
          </button>
        </div>
      </div>

      {/* Interactive Probability Probe */}
      <motion.div
        initial={{ opacity: 0, y: -10 }}
        animate={{ opacity: 1, y: 0 }}
        className="mb-4 rounded-lg bg-quanteon-bg-elevated border border-quanteon-border p-3"
      >
        <div className="flex flex-wrap items-center gap-4 text-sm">
          <span className="text-quanteon-text-secondary">Probe x:</span>
          <input
            type="range"
            min={minX}
            max={maxX}
            step={(maxX - minX) / 1000}
            value={activeQuery}
            onChange={(e) => setQueryValue(parseFloat(e.target.value))}
            className="flex-1 min-w-[200px] accent-quanteon-primary cursor-pointer"
            aria-label={`Adjust query value, current ${valueFormatter(activeQuery)}`}
          />
          <span className="font-mono text-quanteon-primary font-bold min-w-[80px] text-right">
            {valueFormatter(activeQuery)}
          </span>
          <span className="text-quanteon-text-secondary">→ P(X ≤ x) =</span>
          <span className="font-mono text-quanteon-secondary font-bold">
            {probFormatter(queriedProb * 100)}
          </span>
        </div>
      </motion.div>

      <div
        className="relative"
        style={{ width: chartWidth, height: config.height }}
      >
        <ResponsiveContainer width="100%" height="100%">
          <svg ref={svgRef} aria-hidden="true">
            <LineChart data={data} margin={config.margin}>
              <CartesianGrid
                strokeDasharray="3 3"
                stroke={QUANTEON_COLORS.border}
                vertical={false}
                horizontal={showGrid}
              />
              <XAxis
                dataKey="x"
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
                  value: xLabel,
                  position: "insideBottom",
                  offset: -35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <YAxis
                type="number"
                domain={[0, 1]}
                tickFormatter={(v) => probFormatter(v * 100)}
                tick={{
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 11,
                  fontFamily: "var(--font-mono)",
                }}
                axisLine={{ stroke: QUANTEON_COLORS.border }}
                tickLine={{ stroke: QUANTEON_COLORS.border }}
                label={{
                  value: "Probability P(X ≤ x)",
                  angle: -90,
                  position: "insideLeft",
                  offset: 35,
                  fill: QUANTEON_COLORS.textSecondary,
                  fontSize: 12,
                }}
              />
              <Tooltip
                contentStyle={{
                  backgroundColor: QUANTEON_COLORS.bgElevated,
                  borderColor: QUANTEON_COLORS.border,
                  borderRadius: "8px",
                  color: QUANTEON_COLORS.textPrimary,
                  fontSize: "12px",
                }}
                formatter={(val: any, name: any) => [
                  probFormatter(Number(val) * 100),
                  name === "empirical" ? empiricalLabel : theoreticalLabel,
                ]}
                labelFormatter={(label) =>
                  `x = ${valueFormatter(Number(label))}`
                }
                wrapperStyle={{ pointerEvents: "none" }}
              />

              {showLegend && (
                <Legend
                  wrapperStyle={{ paddingTop: 20 }}
                  formatter={(value) =>
                    value === "empirical" ? empiricalLabel : theoreticalLabel
                  }
                  iconType="line"
                />
              )}

              {/* Probe lines */}
              <AnimatePresence>
                <ReferenceLine
                  key="probe-x"
                  x={activeQuery}
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={1.5}
                  strokeDasharray="4 4"
                  label={{
                    value: `x = ${valueFormatter(activeQuery)}`,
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
                <ReferenceLine
                  key="probe-y"
                  y={queriedProb}
                  stroke={QUANTEON_COLORS.highlight}
                  strokeWidth={1.5}
                  strokeDasharray="4 4"
                  label={{
                    value: `P = ${probFormatter(queriedProb * 100)}`,
                    position: "left",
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
              </AnimatePresence>

              {/* Quantile markers */}
              {quantileMarkers.length > 0 &&
                quantilePositions.map((q, i) => (
                  <AnimatePresence key={`quantile-${i}`}>
                    <ReferenceLine
                      x={q.x}
                      stroke={QUANTEON_COLORS.warning}
                      strokeWidth={focusedQuantile === i ? 2 : 1}
                      strokeDasharray="3 3"
                      opacity={focusedQuantile === i ? 1 : 0.6}
                    />
                  </AnimatePresence>
                ))}

              <Line
                type="monotone"
                dataKey="empirical"
                stroke={QUANTEON_COLORS.primary}
                strokeWidth={2.5}
                dot={false}
                isAnimationActive={true}
                animationDuration={animationDuration}
                animationEasing={easeOutCubic}
                name="empirical"
              />

              {showTheoretical && data[0]?.theoretical !== undefined && (
                <Line
                  type="monotone"
                  dataKey="theoretical"
                  stroke={QUANTEON_COLORS.secondary}
                  strokeWidth={2}
                  strokeDasharray="4 4"
                  dot={false}
                  isAnimationActive={true}
                  animationDuration={animationDuration}
                  animationEasing={easeOutCubic}
                  name="theoretical"
                />
              )}
            </LineChart>
          </svg>
        </ResponsiveContainer>
      </div>

      {/* Quantile reference table */}
      {quantileMarkers.length > 0 && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          className="mt-4 overflow-x-auto"
        >
          <table
            className="w-full text-sm text-left"
            role="table"
            aria-label="Quantile reference values"
          >
            <thead>
              <tr className="border-b border-quanteon-border">
                <th className="pb-2 text-quanteon-text-secondary font-medium">
                  Quantile
                </th>
                <th className="pb-2 text-quanteon-text-secondary font-medium">
                  Value (x)
                </th>
                <th className="pb-2 text-quanteon-text-secondary font-medium">
                  P(X ≤ x)
                </th>
              </tr>
            </thead>
            <tbody>
              {quantilePositions.map((q, i) => (
                <tr
                  key={i}
                  className={clsx(
                    "border-b border-quanteon-border/50 transition-colors",
                    focusedQuantile === i && "bg-quanteon-highlight/10",
                  )}
                  onMouseEnter={() => setFocusedQuantile(i)}
                  onMouseLeave={() => setFocusedQuantile(null)}
                >
                  <td className="py-2 text-quanteon-text-secondary font-mono">
                    {(q.quantile * 100).toFixed(0)}%
                  </td>
                  <td className="py-2 text-quanteon-text-primary font-mono">
                    {valueFormatter(q.x)}
                  </td>
                  <td className="py-2 text-quanteon-secondary font-mono">
                    {probFormatter(q.y * 100)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </motion.div>
      )}
    </motion.div>
  );
};

export default CDFChart;
