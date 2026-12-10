import React, { useMemo } from "react";
import { cn } from "@/utils/cn";
import {
  CheckCircle2,
  AlertCircle,
  Clock,
  RotateCcw,
  XCircle,
} from "lucide-react";

export type ActivityStatus =
  "completed" | "running" | "paused" | "failed" | "pending";

export interface ActivityItem {
  id: string;
  timestamp: Date | string | number;
  title: string;
  description?: string;
  status: ActivityStatus;
  metadata?: Record<string, string | number>;
  onClick?: () => void;
}

interface ActivityFeedProps {
  items: ActivityItem[];
  maxItems?: number;
  showTimestamp?: boolean;
  compact?: boolean;
  className?: string;
}

const statusConfig: Record<
  ActivityStatus,
  {
    icon: React.ComponentType<{ className?: string }>;
    color: string;
    label: string;
  }
> = {
  completed: {
    icon: CheckCircle2,
    color: "text-quanteon-secondary",
    label: "Completed",
  },
  running: {
    icon: RotateCcw,
    color: "text-quanteon-primary animate-spin",
    label: "Running",
  },
  paused: { icon: Clock, color: "text-quanteon-warning", label: "Paused" },
  failed: { icon: XCircle, color: "text-quanteon-error", label: "Failed" },
  pending: {
    icon: AlertCircle,
    color: "text-quanteon-text-secondary/60",
    label: "Pending",
  },
};

function formatTimestamp(timestamp: Date | string | number): string {
  const date = new Date(timestamp);
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffMins = Math.floor(diffMs / 60000);
  const diffHours = Math.floor(diffMs / 3600000);
  const diffDays = Math.floor(diffMs / 86400000);

  if (diffMins < 1) return "Just now";
  if (diffMins < 60) return `${diffMins}m ago`;
  if (diffHours < 24) return `${diffHours}h ago`;
  if (diffDays < 7) return `${diffDays}d ago`;
  return date.toLocaleDateString();
}

export const ActivityFeed: React.FC<ActivityFeedProps> = ({
  items,
  maxItems = 10,
  showTimestamp = true,
  compact = false,
  className,
}) => {
  const displayItems = useMemo(
    () => items.slice(0, maxItems),
    [items, maxItems],
  );

  if (displayItems.length === 0) {
    return (
      <div className={cn("text-center py-8", className)}>
        <Clock className="h-8 w-8 mx-auto text-quanteon-text-secondary/40 mb-2" />
        <p className="text-quanteon-text-secondary text-sm">
          No recent activity
        </p>
      </div>
    );
  }

  return (
    <div className={cn("space-y-3", className)}>
      {displayItems.map((item, index) => {
        const config = statusConfig[item.status];
        const Icon = config.icon;
        const timeStr = formatTimestamp(item.timestamp);

        return (
          <div
            key={item.id}
            className={cn(
              "flex items-start gap-3",
              "rounded-lg border border-quanteon-border bg-quanteon-bg-elevated/50",
              "transition-all duration-200",
              "hover:border-quanteon-border/80",
              item.onClick && "cursor-pointer",
              compact ? "p-2.5" : "p-3",
            )}
            onClick={item.onClick}
            role={item.onClick ? "button" : undefined}
            tabIndex={item.onClick ? 0 : undefined}
            onKeyDown={(e) => {
              if (item.onClick && (e.key === "Enter" || e.key === " ")) {
                e.preventDefault();
                item.onClick?.();
              }
            }}
          >
            <div
              className={cn(
                "flex-shrink-0 flex items-center justify-center w-8 h-8 rounded-lg",
                `bg-${config.color.replace("text-", "").replace("/", "-")}/15`,
                config.color,
              )}
              aria-hidden="true"
            >
              <Icon className={cn("h-4 w-4", compact && "h-3.5 w-3.5")} />
            </div>

            <div className="flex-1 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <p
                  className={cn(
                    "font-medium text-quanteon-text-primary truncate",
                    compact && "text-sm",
                  )}
                >
                  {item.title}
                </p>
                {showTimestamp && (
                  <span
                    className={cn(
                      "flex-shrink-0 text-[10px] text-quanteon-text-secondary font-mono",
                      compact && "hidden sm:inline",
                    )}
                  >
                    {timeStr}
                  </span>
                )}
              </div>

              {item.description && (
                <p
                  className={cn(
                    "text-quanteon-text-secondary truncate mt-0.5",
                    compact && "text-xs",
                    !compact && "text-sm",
                  )}
                >
                  {item.description}
                </p>
              )}

              {item.metadata && !compact && (
                <div className="flex flex-wrap gap-2 mt-2">
                  {Object.entries(item.metadata).map(([key, value]) => (
                    <span
                      key={key}
                      className="text-[10px] font-mono text-quanteon-text-secondary/80 px-2 py-0.5 rounded bg-quanteon-bg border border-quanteon-border"
                    >
                      {key}: {value}
                    </span>
                  ))}
                </div>
              )}
            </div>

            <span
              className={cn(
                "flex-shrink-0 px-2 py-0.5 rounded text-[10px] font-medium uppercase tracking-wider",
                compact && "hidden sm:inline-flex",
                `bg-${config.color.replace("text-", "").replace("/", "-")}/15`,
                config.color,
              )}
            >
              {config.label}
            </span>
          </div>
        );
      })}

      {items.length > maxItems && (
        <div className="text-center pt-2">
          <button
            className="text-xs text-quanteon-primary hover:underline font-medium"
            type="button"
          >
            View all {items.length} activities
          </button>
        </div>
      )}
    </div>
  );
};

export default ActivityFeed;
