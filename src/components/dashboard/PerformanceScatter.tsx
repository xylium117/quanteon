import React, { useMemo } from "react";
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
import { motion } from "framer-motion";
import { cn } from "@/utils/cn";
import {
  QUANTEON_COLORS,
  createValueFormatter,
  defaultFormatter as chartDefaultFormatter,
  createChartAriaProps,
} from "@/components/charts/chartUtils";

export interface PerformancePoint {
  name: string;
  iterations: number;
  timeMs: number;
  color?: string;
  metadata?: Record<string, string | number>;
}

interface PerformanceScatterProps {
  data: PerformancePoint[];
  title?: string;
  subtitle?: string;
  height?: number;
  logX?: boolean;
  logY?: boolean;
  showGrid?: boolean;
  className?: string;
  "aria-label"?: string;
}

const localDefaultFormatter = createValueFormatter({ decimals: 0 });
const msFormatter = createValueFormatter({ decimals: 1 });

export const PerformanceScatter: React.FC<PerformanceScatterProps> = ({
  data,
  title,
  subtitle,
  height = 280,
  logX = false,
  logY = false,
  showGrid = true,
  className,
  "aria-label": ariaLabel = "Performance scatter plot",
}) => {
  const chartData = useMemo(
    () =>
      data.map((d, i) => ({
        ...d,
        color: d.color || QUANTEON_COLORS.primary,
        iterationLabel:
          d.iterations >= 1000
            ? `${(d.iterations / 1000).toFixed(1)}k`
            : `${d.iterations}`,
      })),
    [data],
  );

  const xExtent = useMemo(() => {
    const values = data.map((d) => d.iterations).filter((v) => v > 0);
    return values.length
      ? [Math.min(...values), Math.max(...values)]
      : [1000, 100000];
  }, [data]);

  const yExtent = useMemo(() => {
    const values = data.map((d) => d.timeMs).filter((v) => v > 0);
    return values.length
      ? [Math.min(...values) * 0.8, Math.max(...values) * 1.2]
      : [0, 100];
  }, [data]);

  const description = useMemo(
    () =>
      `Scatter plot with ${data.length} experiments. X: Iterations (${xExtent[0].toLocaleString()} to ${xExtent[1].toLocaleString()}). Y: Time in ms (${yExtent[0].toFixed(1)} to ${yExtent[1].toFixed(1)}).`,
    [data, xExtent, yExtent],
  );

  const CustomTooltip = React.useCallback(
    ({
      active,
      payload,
    }: {
      active?: boolean;
      payload?: Array<{
        value: number;
        name: string;
        payload: PerformancePoint;
      }>;
    }) => {
      if (!active || !payload || !payload[0]) return null;
      const item = payload[0].payload;
      return (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className={cn(
            "bg-quanteon-bg-elevated border border-quanteon-border rounded-lg p-3 shadow-lg",
            "min-w-[200px]",
          )}
        >
          <p className="text-quanteon-text-primary font-medium mb-2">
            {item.name}
          </p>
          <div className="flex items-center gap-2 text-sm">
            <span
              className="w-2 h-2 rounded-full flex-shrink-0"
              style={{ backgroundColor: item.color }}
            />
            <span className="text-quanteon-text-primary font-mono">
              {localDefaultFormatter(item.iterations)} iterations
            </span>
          </div>
          <div className="flex items-center gap-2 text-sm mt-1">
            <span
              className="w-2 h-2 rounded-full flex-shrink-0"
              style={{ backgroundColor: QUANTEON_COLORS.secondary }}
            />
            <span className="text-quanteon-secondary font-mono">
              {msFormatter(item.timeMs)} ms
            </span>
          </div>
          {item.metadata && (
            <div className="mt-2 pt-2 border-t border-quanteon-border">
              {Object.entries(item.metadata).map(([key, value]) => (
                <p
                  key={key}
                  className="text-[10px] text-quanteon-text-secondary font-mono"
                >
                  {key}: {value}
                </p>
              ))}
            </div>
          )}
        </motion.div>
      );
    },
    [],
  );

  return (
    <div className={cn("flex flex-col", className)}>
      {(title || subtitle) && (
        <div className="mb-4">
          {title && (
            <h3 className="text-quanteon-text-primary font-semibold text-sm mb-1">
              {title}
            </h3>
          )}
          {subtitle && (
            <p className="text-quanteon-text-secondary text-xs">{subtitle}</p>
          )}
        </div>
      )}

      <div className="relative" style={{ width: "100%", height }}>
        <ResponsiveContainer width="100%" height="100%">
          <ScatterChart margin={{ top: 10, right: 10, left: 50, bottom: 40 }}>
            <CartesianGrid
              strokeDasharray="3 3"
              stroke={QUANTEON_COLORS.border}
              opacity={0.6}
              vertical={showGrid}
              horizontal={showGrid}
            />
            <XAxis
              type="number"
              dataKey="iterations"
              scale={logX ? "log" : "linear"}
              domain={logX ? undefined : ["dataMin", "dataMax"]}
              tickFormatter={localDefaultFormatter}
              tick={{
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 10,
                fontFamily: "var(--font-mono)",
              }}
              axisLine={{ stroke: QUANTEON_COLORS.border }}
              tickLine={{ stroke: QUANTEON_COLORS.border }}
              label={{
                value: "Iterations",
                position: "insideBottom",
                offset: -30,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 11,
              }}
              interval={0}
            />
            <YAxis
              type="number"
              dataKey="timeMs"
              scale={logY ? "log" : "linear"}
              domain={logY ? undefined : ["dataMin", "dataMax"]}
              tickFormatter={msFormatter}
              tick={{
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 10,
                fontFamily: "var(--font-mono)",
              }}
              axisLine={{ stroke: QUANTEON_COLORS.border }}
              tickLine={{ stroke: QUANTEON_COLORS.border }}
              label={{
                value: "Time (ms)",
                angle: -90,
                position: "insideLeft",
                offset: 40,
                fill: QUANTEON_COLORS.textSecondary,
                fontSize: 11,
              }}
            />
            <Tooltip
              content={<CustomTooltip />}
              wrapperStyle={{ pointerEvents: "none" }}
            />

            <Scatter
              name="Experiments"
              data={chartData}
              fill={QUANTEON_COLORS.primary}
              stroke={QUANTEON_COLORS.primaryLight}
              strokeWidth={1.5}
            >
              {chartData.map((entry, index) => (
                <motion.circle
                  key={`point-${index}`}
                  cx={entry.iterations}
                  cy={entry.timeMs}
                  r={7}
                  fill={entry.color}
                  stroke={QUANTEON_COLORS.bg}
                  strokeWidth={2}
                  style={{
                    filter: "drop-shadow(0 2px 4px rgba(0,0,0,0.3))",
                  }}
                  initial={{ r: 0 }}
                  animate={{ r: 7 }}
                  transition={{ delay: index * 50, duration: 300 }}
                />
              ))}
            </Scatter>
          </ScatterChart>
        </ResponsiveContainer>
      </div>

      <div
        className="sr-only"
        {...createChartAriaProps(ariaLabel, description, "performance-scatter")}
      />
    </div>
  );
};

export default PerformanceScatter;
