import React from "react";
import { cn } from "@/utils/cn";
import type { LucideIcon } from "lucide-react";

export type MetricColor =
  | "primary"
  | "secondary"
  | "success"
  | "highlight"
  | "warning"
  | "error"
  | "muted";

interface MetricCardProps {
  value: string | number;
  label: string;
  icon?: LucideIcon;
  trend?: {
    value: number | string;
    label?: string;
    positive?: boolean;
  };
  color?: MetricColor;
  size?: "sm" | "md" | "lg";
  className?: string;
  onClick?: () => void;
}

const colorStyles: Record<MetricColor, string> = {
  primary: "text-quanteon-primary",
  secondary: "text-quanteon-secondary",
  success: "text-quanteon-success",
  highlight: "text-quanteon-highlight",
  warning: "text-quanteon-warning",
  error: "text-quanteon-error",
  muted: "text-quanteon-text-secondary",
};

const iconColorStyles: Record<MetricColor, string> = {
  primary: "text-quanteon-primary",
  secondary: "text-quanteon-secondary",
  success: "text-quanteon-success",
  highlight: "text-quanteon-highlight",
  warning: "text-quanteon-warning",
  error: "text-quanteon-error",
  muted: "text-quanteon-text-secondary/60",
};

const sizeStyles = {
  sm: "p-3 gap-2",
  md: "p-4 gap-3",
  lg: "p-5 gap-4",
};

const valueSizeStyles = {
  sm: "text-xl",
  md: "text-2xl",
  lg: "text-3xl",
};

export const MetricCard: React.FC<MetricCardProps> = ({
  value,
  label,
  icon,
  trend,
  color = "primary",
  size = "md",
  className,
  onClick,
}) => {
  const isInteractive = typeof onClick === "function";

  return (
    <div
      className={cn(
        "rounded-xl bg-quanteon-bg-elevated border border-quanteon-border",
        "flex flex-col",
        "transition-all duration-200",
        isInteractive &&
          "cursor-pointer hover:border-quanteon-primary/50 hover:shadow-lg hover:shadow-quanteon-primary/10",
        sizeStyles[size],
        className,
      )}
      onClick={onClick}
      role={isInteractive ? "button" : undefined}
      tabIndex={isInteractive ? 0 : undefined}
      onKeyDown={(e) => {
        if (isInteractive && (e.key === "Enter" || e.key === " ")) {
          e.preventDefault();
          onClick?.();
        }
      }}
    >
      <div className="flex items-start justify-between">
        <div className="flex flex-col gap-1 min-w-0">
          <p className={cn("font-medium truncate", colorStyles[color])}>
            {label}
          </p>
          <p
            className={cn(
              "font-mono font-bold tabular-nums truncate",
              valueSizeStyles[size],
              colorStyles[color],
            )}
          >
            {value}
          </p>
        </div>
        {icon && (
          <span
            className={cn(
              "flex-shrink-0 p-1.5 rounded-lg bg-quanteon-bg/50",
              iconColorStyles[color],
            )}
            aria-hidden="true"
          >
            {React.createElement(icon, {
              className: cn(
                size === "sm" && "h-4 w-4",
                size === "md" && "h-5 w-5",
                size === "lg" && "h-6 w-6",
              ),
            })}
          </span>
        )}
      </div>

      {trend && (
        <div
          className={cn(
            "flex items-center gap-1 mt-2",
            trend.positive ? "text-quanteon-secondary" : "text-quanteon-error",
          )}
        >
          <span
            className="font-mono text-xs"
            aria-label={trend.positive ? "Positive trend" : "Negative trend"}
          >
            {trend.positive ? "▲" : "▼"}{" "}
            {typeof trend.value === "number"
              ? `${Math.abs(trend.value).toFixed(1)}%`
              : trend.value}
          </span>
          {trend.label && (
            <span className="text-[10px] text-quanteon-text-secondary">
              {trend.label}
            </span>
          )}
        </div>
      )}
    </div>
  );
};

export default MetricCard;
