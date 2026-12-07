import React, { useMemo } from "react";
import {
  ResponsiveContainer,
  PieChart,
  Pie,
  Cell,
  Tooltip,
  Legend,
} from "recharts";
import { motion } from "framer-motion";
import { cn } from "@/utils/cn";
import {
  QUANTEON_COLORS,
  createValueFormatter,
  defaultFormatter,
  createChartAriaProps,
} from "@/components/charts/chartUtils";

export interface DistributionDonutData {
  name: string;
  count: number;
  color?: string;
}

interface DistributionDonutProps {
  data: DistributionDonutData[];
  title?: string;
  subtitle?: string;
  height?: number;
  innerRadius?: number;
  outerRadius?: number;
  showLegend?: boolean;
  showLabels?: boolean;
  className?: string;
  "aria-label"?: string;
}

const QUANTEON_PALETTE = [
  QUANTEON_COLORS.primary,
  QUANTEON_COLORS.secondary,
  QUANTEON_COLORS.highlight,
  QUANTEON_COLORS.warning,
  QUANTEON_COLORS.error,
  QUANTEON_COLORS.series[5],
  QUANTEON_COLORS.primaryLight,
  QUANTEON_COLORS.secondaryLight,
];

export const DistributionDonut: React.FC<DistributionDonutProps> = ({
  data,
  title,
  subtitle,
  height = 280,
  innerRadius = 60,
  outerRadius = 100,
  showLegend = true,
  showLabels = true,
  className,
  "aria-label": ariaLabel = "Distribution usage donut chart",
}) => {
  const total = useMemo(
    () => data.reduce((sum, d) => sum + d.count, 0),
    [data],
  );

  const chartData = useMemo(
    () =>
      data.map((d, i) => ({
        ...d,
        color: d.color || QUANTEON_PALETTE[i % QUANTEON_PALETTE.length],
        percentage: total > 0 ? ((d.count / total) * 100).toFixed(1) : "0",
      })),
    [data, total],
  );

  const description = useMemo(
    () =>
      `Donut chart showing ${data.length} distribution types. Total: ${total}. ` +
      data.map((d) => `${d.name}: ${d.count}`).join(", "),
    [data, total],
  );

  interface ChartDataWithPercentage extends DistributionDonutData {
    percentage: string;
  }

  const CustomTooltip = React.useCallback(
    ({
      active,
      payload,
    }: {
      active?: boolean;
      payload?: Array<{
        value: number;
        name: string;
        payload: ChartDataWithPercentage;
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
            "min-w-[180px]",
          )}
        >
          <div
            className="flex items-center gap-2 mb-1"
            style={{ color: item.color }}
          >
            <span
              className="w-3 h-3 rounded-full"
              style={{ backgroundColor: item.color }}
            />
            <span className="font-medium text-quanteon-text-primary">
              {item.name}
            </span>
          </div>
          <p className="text-quanteon-text-primary font-mono text-sm">
            Count:{" "}
            <span className="font-semibold">
              {defaultFormatter(item.count)}
            </span>
          </p>
          <p className="text-quanteon-text-secondary text-xs">
            {item.percentage}% of total
          </p>
        </motion.div>
      );
    },
    [],
  );

  return (
    <div className={cn("flex flex-col items-center", className)}>
      {(title || subtitle) && (
        <div className="w-full text-center mb-4">
          {title && (
            <h3 className="text-quanteon-text-primary font-semibold text-sm mb-1">
              {title}
            </h3>
          )}
          {subtitle && (
            <p className="text-quanteon-text-secondary text-xs">
              Total:{" "}
              <span className="font-mono text-quanteon-text-primary">
                {total}
              </span>
            </p>
          )}
        </div>
      )}

      <div className="relative" style={{ width: "100%", height }}>
        <ResponsiveContainer width="100%" height="100%">
          <PieChart>
            <Pie
              data={chartData}
              cx="50%"
              cy="50%"
              innerRadius={innerRadius}
              outerRadius={outerRadius}
              paddingAngle={2}
              dataKey="count"
              nameKey="name"
              label={
                showLabels
                  ? (props: { name?: string; percent?: number }) => {
                      const percent = props.percent ?? 0;
                      return percent > 0.05 && props.name
                        ? `${props.name} ${(percent * 100).toFixed(0)}%`
                        : null;
                    }
                  : false
              }
              labelLine={showLabels}
            >
              {chartData.map((entry, index) => (
                <Cell
                  key={`slice-${index}`}
                  fill={entry.color}
                  stroke={QUANTEON_COLORS.bg}
                  strokeWidth={2}
                />
              ))}
            </Pie>
            <Tooltip
              content={<CustomTooltip />}
              wrapperStyle={{ pointerEvents: "none" }}
            />
            {showLegend && (
              <Legend
                wrapperStyle={{ paddingTop: 10 }}
                formatter={(value) => value}
                iconType="circle"
                layout="vertical"
                align="right"
                verticalAlign="middle"
                height={height}
              />
            )}
          </PieChart>
        </ResponsiveContainer>
      </div>

      <div
        className="sr-only"
        {...createChartAriaProps(ariaLabel, description, "distribution-donut")}
      />
    </div>
  );
};

export default DistributionDonut;
