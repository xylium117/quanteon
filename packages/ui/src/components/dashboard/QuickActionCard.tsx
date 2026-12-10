import React from "react";
import { cn } from "@/utils/cn";
import type { LucideIcon } from "lucide-react";

export type QuickActionColor =
  "primary" | "secondary" | "success" | "highlight" | "warning" | "error";

interface QuickActionCardProps {
  icon: LucideIcon;
  title: string;
  description: string;
  color?: QuickActionColor;
  size?: "sm" | "md" | "lg";
  onClick?: () => void;
  disabled?: boolean;
  loading?: boolean;
  className?: string;
  badge?: string;
}

const colorStyles: Record<QuickActionColor, string> = {
  primary: "border-quanteon-primary/30 hover:border-quanteon-primary/60",
  secondary: "border-quanteon-secondary/30 hover:border-quanteon-secondary/60",
  success: "border-quanteon-success/30 hover:border-quanteon-success/60",
  highlight: "border-quanteon-highlight/30 hover:border-quanteon-highlight/60",
  warning: "border-quanteon-warning/30 hover:border-quanteon-warning/60",
  error: "border-quanteon-error/30 hover:border-quanteon-error/60",
};

const iconColorStyles: Record<QuickActionColor, string> = {
  primary: "text-quanteon-primary bg-quanteon-primary/15",
  secondary: "text-quanteon-secondary bg-quanteon-secondary/15",
  success: "text-quanteon-success bg-quanteon-success/15",
  highlight: "text-quanteon-highlight bg-quanteon-highlight/15",
  warning: "text-quanteon-warning bg-quanteon-warning/15",
  error: "text-quanteon-error bg-quanteon-error/15",
};

const sizeStyles = {
  sm: "p-3 gap-2 text-sm",
  md: "p-4 gap-3",
  lg: "p-5 gap-4 text-lg",
};

const iconSizeStyles = {
  sm: "w-8 h-8",
  md: "w-10 h-10",
  lg: "w-12 h-12",
};

export const QuickActionCard: React.FC<QuickActionCardProps> = ({
  icon: Icon,
  title,
  description,
  color = "primary",
  size = "md",
  onClick,
  disabled = false,
  loading = false,
  className,
  badge,
}) => {
  const isInteractive = typeof onClick === "function" && !disabled && !loading;

  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled || loading}
      className={cn(
        "relative flex flex-col w-full h-full",
        "rounded-xl border bg-quanteon-bg-elevated/50",
        "transition-all duration-200",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-quanteon-primary/40 focus-visible:ring-offset-2 focus-visible:ring-offset-quanteon-bg",
        isInteractive &&
          "cursor-pointer hover:shadow-lg hover:shadow-quanteon-primary/10 hover:border-quanteon-primary/50 hover:-translate-y-0.5",
        isInteractive && "active:scale-[0.98] active:translate-y-0",
        (disabled || loading) && "opacity-50 cursor-not-allowed",
        colorStyles[color],
        sizeStyles[size],
        className,
      )}
      aria-busy={loading}
      aria-disabled={disabled || loading}
      aria-label={loading ? `Loading ${title}...` : title}
    >
      <div className="flex items-start justify-between w-full gap-4">
        <div className="flex flex-col gap-2 flex-1 min-w-0">
          <div className="flex items-center gap-2">
            <span
              className={cn(
                "flex-shrink-0 rounded-lg flex items-center justify-center",
                iconSizeStyles[size],
                iconColorStyles[color],
              )}
              aria-hidden="true"
            >
              <Icon
                className={cn(
                  size === "sm" && "h-4 w-4",
                  size === "md" && "h-5 w-5",
                  size === "lg" && "h-6 w-6",
                )}
              />
            </span>
            {badge && (
              <span
                className={cn(
                  "flex-shrink-0 px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wider",
                  color === "primary" &&
                    "bg-quanteon-primary/20 text-quanteon-primary",
                  color === "secondary" &&
                    "bg-quanteon-secondary/20 text-quanteon-secondary",
                  color === "highlight" &&
                    "bg-quanteon-highlight/20 text-quanteon-highlight",
                  color === "warning" &&
                    "bg-quanteon-warning/20 text-quanteon-warning",
                  color === "error" &&
                    "bg-quanteon-error/20 text-quanteon-error",
                )}
              >
                {badge}
              </span>
            )}
          </div>
          <h3
            className={cn(
              "font-semibold text-quanteon-text-primary truncate",
              size === "sm" && "text-sm",
            )}
          >
            {title}
          </h3>
          <p
            className={cn(
              "text-quanteon-text-secondary leading-relaxed truncate",
              size === "sm" && "text-xs",
              size === "md" && "text-sm",
              size === "lg" && "text-base",
            )}
          >
            {description}
          </p>
        </div>
        {isInteractive && !loading && (
          <span
            className="flex-shrink-0 text-quanteon-text-secondary/60 transition-transform duration-200 group-hover:translate-x-1"
            aria-hidden="true"
          >
            →
          </span>
        )}
      </div>

      {loading && (
        <div className="absolute inset-0 flex items-center justify-center bg-quanteon-bg/80 rounded-xl">
          <svg
            className="animate-spin h-6 w-6 text-quanteon-primary"
            viewBox="0 0 24 24"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
          >
            <circle
              className="opacity-25"
              cx="12"
              cy="12"
              r="10"
              stroke="currentColor"
              strokeWidth="3"
            />
            <path
              className="opacity-75"
              fill="currentColor"
              d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
            />
          </svg>
        </div>
      )}
    </button>
  );
};

export default QuickActionCard;
