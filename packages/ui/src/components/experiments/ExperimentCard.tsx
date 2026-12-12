import React, { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { motion } from "framer-motion";
import { cn } from "@/utils/cn";
import {
  Play,
  Copy,
  Trash2,
  FileJson,
  FileSpreadsheet,
  FileText,
  Tag,
  Star,
  MoreVertical,
  ExternalLink,
  Clock,
  Database,
  Zap,
} from "lucide-react";
import {
  Card,
  CardContent,
  CardHeader,
  type CardProps,
} from "@/components/ui/Card";
import { Badge, StatusBadge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import {
  Dropdown,
  DropdownTrigger,
  type DropdownProps,
  type DropdownItem,
} from "@/components/ui/Dropdown";
import type { StoredExperiment, ExperimentModel } from "@quanteon/core";

export interface ExperimentCardProps extends Omit<
  CardProps,
  "children" | "header" | "footer" | "variant"
> {
  experiment: StoredExperiment;
  variant?: "default" | "compact" | "detailed";
  showActions?: boolean;
  showTags?: boolean;
  showFavorite?: boolean;
  showStatus?: boolean;
  onRun?: (experiment: StoredExperiment) => void;
  onDuplicate?: (id: string) => void;
  onDelete?: (id: string) => void;
  onExportJson?: (experiment: StoredExperiment) => void;
  onExportCsv?: (experiment: StoredExperiment) => void;
  onExportReport?: (experiment: StoredExperiment) => void;
  onToggleFavorite?: (id: string, isFavorite: boolean) => void;
  onTagClick?: (tag: string) => void;
  onOpenDetail?: (experiment: StoredExperiment) => void;
  customActions?: ReactNode;
  className?: string;
}

const formatTimestamp = (timestamp: number): string => {
  const date = new Date(timestamp);
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
  const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
  const diffMinutes = Math.floor(diffMs / (1000 * 60));

  if (diffDays > 0) {
    return `${diffDays}d ago`;
  }
  if (diffHours > 0) {
    return `${diffHours}h ago`;
  }
  if (diffMinutes > 0) {
    return `${diffMinutes}m ago`;
  }
  return "Just now";
};

const formatNumber = (num: number): string => {
  if (num >= 1000000) return `${(num / 1000000).toFixed(1)}M`;
  if (num >= 1000) return `${(num / 1000).toFixed(1)}K`;
  return num.toString();
};

const getExperimentStatus = (
  experiment: StoredExperiment,
): "idle" | "running" | "success" | "error" => {
  if (!experiment.results) return "idle";
  return "success";
};

function VariableChips({
  variables,
}: {
  variables: ExperimentModel["variables"];
}) {
  return (
    <div className="flex flex-wrap gap-1.5">
      {variables.slice(0, 4).map((v) => (
        <Badge
          key={v.id}
          variant="subtle"
          size="sm"
          shape="pill"
          className="font-mono text-[10px] px-2 py-0.5"
        >
          {v.symbol} ~ {v.distribution}
        </Badge>
      ))}
      {variables.length > 4 && (
        <Badge variant="outline" size="sm" shape="pill" className="text-[10px]">
          +{variables.length - 4} more
        </Badge>
      )}
    </div>
  );
}

function MetricRow({
  label,
  value,
  icon,
}: {
  label: string;
  value: string;
  icon?: ReactNode;
}) {
  return (
    <div className="flex items-center gap-2 text-xs text-quanteon-text-secondary">
      {icon && (
        <span className="h-3.5 w-3.5 text-quanteon-text-secondary/50">
          {icon}
        </span>
      )}
      <span className="font-medium text-quanteon-text-primary">{label}</span>
      <span className="font-mono text-quanteon-text-secondary">{value}</span>
    </div>
  );
}

export const ExperimentCard = forwardRef<HTMLDivElement, ExperimentCardProps>(
  (
    {
      experiment,
      variant = "default",
      showActions = true,
      showTags = true,
      showFavorite = true,
      showStatus = true,
      onRun,
      onDuplicate,
      onDelete,
      onExportJson,
      onExportCsv,
      onExportReport,
      onToggleFavorite,
      onTagClick,
      onOpenDetail,
      customActions,
      className,
      ...props
    },
    ref,
  ) => {
    const { model, results, tags = [], isFavorite } = experiment;
    const hasResults = !!results;
    const status = getExperimentStatus(experiment);

    const dropdownItems: DropdownProps["items"] = [
      {
        label: "Open in Studio",
        icon: <Play className="h-4 w-4" />,
        onClick: () => onRun?.(experiment),
        disabled: !showActions,
      },
      { label: "", divider: true },
      {
        label: "Duplicate",
        icon: <Copy className="h-4 w-4" />,
        onClick: () => onDuplicate?.(experiment.id),
      },
      { label: "", divider: true },
      {
        label: "Export JSON",
        icon: <FileJson className="h-4 w-4" />,
        onClick: () => onExportJson?.(experiment),
      },
      {
        label: "Export CSV",
        icon: <FileSpreadsheet className="h-4 w-4" />,
        onClick: () => onExportCsv?.(experiment),
        disabled: !hasResults,
      },
      {
        label: "Generate Report",
        icon: <FileText className="h-4 w-4" />,
        onClick: () => onExportReport?.(experiment),
        disabled: !hasResults,
      },
      { label: "", divider: true },
      {
        label: isFavorite ? "Remove from Favorites" : "Add to Favorites",
        icon: isFavorite ? <Star className="h-4 w-4" /> : null,
        onClick: () => onToggleFavorite?.(experiment.id, !isFavorite),
      },
      {
        label: "Delete",
        icon: <Trash2 className="h-4 w-4" />,
        danger: true,
        onClick: () => onDelete?.(experiment.id),
      },
    ];

    const renderCompact = () => (
      <div className="flex items-center gap-4 p-3">
        <div
          className="flex items-center gap-3 flex-1 min-w-0 cursor-pointer"
          onClick={() => onOpenDetail?.(experiment)}
        >
          <div className="flex items-center gap-2">
            {showFavorite && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleFavorite?.(experiment.id, !isFavorite);
                }}
                className="p-1 rounded text-quanteon-text-secondary hover:text-quanteon-warning transition-colors"
                aria-label={
                  isFavorite ? "Remove from favorites" : "Add to favorites"
                }
              >
                <Star
                  className={cn(
                    "h-4 w-4",
                    isFavorite ? "fill-current text-quanteon-warning" : "",
                  )}
                />
              </button>
            )}
            <StatusBadge status={status} size="sm" />
            <div className="flex-1 min-w-0">
              <h4 className="font-semibold text-quanteon-text-primary truncate">
                {model.name}
              </h4>
              <p className="text-xs text-quanteon-text-secondary truncate">
                {model.description}
              </p>
            </div>
          </div>
        </div>

        {showTags && tags.length > 0 && (
          <div className="flex items-center gap-1 flex-wrap">
            {tags.slice(0, 3).map((tag: string) => (
              <Badge
                key={tag}
                variant="outline"
                size="sm"
                shape="pill"
                className="text-[10px] cursor-pointer hover:bg-quanteon-primary/10 hover:text-quanteon-primary"
                onClick={() => onTagClick?.(tag)}
              >
                <Tag className="h-2.5 w-2.5 mr-1" />
                {tag}
              </Badge>
            ))}
            {tags.length > 3 && (
              <Badge
                variant="subtle"
                size="sm"
                shape="pill"
                className="text-[10px]"
              >
                +{tags.length - 3}
              </Badge>
            )}
          </div>
        )}

        <div className="flex items-center gap-1.5 text-xs text-quanteon-text-secondary font-mono">
          <MetricRow
            label="Iterations"
            value={formatNumber(
              results?.iterationsCompleted || model.variables.length * 1000,
            )}
          />
          {hasResults && results?.outputs[0] && (
            <MetricRow
              label="Mean"
              value={results.outputs[0].statistics.mean.toFixed(4)}
            />
          )}
        </div>

        {showActions && (
          <Dropdown
            items={dropdownItems}
            trigger={
              <DropdownTrigger className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors">
                <MoreVertical className="h-4 w-4" />
              </DropdownTrigger>
            }
          />
        )}
      </div>
    );

    const renderDefault = () => (
      <div className="flex flex-col gap-4">
        <CardHeader
          title={model.name}
          subtitle={model.description}
          action={
            <div className="flex items-center gap-1.5">
              {showFavorite && (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleFavorite?.(experiment.id, !isFavorite);
                  }}
                  className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-warning transition-colors"
                  aria-label={
                    isFavorite ? "Remove from favorites" : "Add to favorites"
                  }
                >
                  <Star
                    className={cn(
                      "h-4 w-4",
                      isFavorite ? "fill-current text-quanteon-warning" : "",
                    )}
                  />
                </button>
              )}
              {showActions && (
                <Dropdown
                  items={dropdownItems}
                  trigger={
                    <DropdownTrigger className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors">
                      <MoreVertical className="h-4 w-4" />
                    </DropdownTrigger>
                  }
                />
              )}
            </div>
          }
        />

        <CardContent className="space-y-4">
          {showTags && tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {tags.map((tag: string) => (
                <Badge
                  key={tag}
                  variant="outline"
                  size="sm"
                  shape="pill"
                  className="cursor-pointer hover:bg-quanteon-primary/10 hover:text-quanteon-primary"
                  onClick={() => onTagClick?.(tag)}
                >
                  <Tag className="h-3 w-3 mr-1" />
                  {tag}
                </Badge>
              ))}
            </div>
          )}

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <MetricRow
              label="Variables"
              value={model.variables.length.toString()}
              icon={<Zap className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Parameters"
              value={model.parameters.length.toString()}
              icon={<Database className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Expressions"
              value={model.expressions.length.toString()}
              icon={<ExternalLink className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Iterations"
              value={formatNumber(
                results?.iterationsCompleted || config.iterations,
              )}
              icon={<Clock className="h-3.5 w-3.5" />}
            />
          </div>

          <VariableChips variables={model.variables} />

          {hasResults && results.outputs[0] && (
            <div className="pt-2 border-t border-quanteon-border/50">
              <h5 className="text-xs font-semibold text-quanteon-text-secondary uppercase tracking-wider mb-2">
                Latest Results
              </h5>
              <div className="grid grid-cols-2 gap-3 text-xs">
                <div>
                  <span className="text-quanteon-text-secondary">Mean</span>
                  <p className="font-mono text-quanteon-text-primary font-bold">
                    {results.outputs[0].statistics.mean.toFixed(4)}
                  </p>
                </div>
                <div>
                  <span className="text-quanteon-text-secondary">Std Dev</span>
                  <p className="font-mono text-quanteon-text-secondary">
                    {results.outputs[0].statistics.standardDeviation.toFixed(4)}
                  </p>
                </div>
                <div>
                  <span className="text-quanteon-text-secondary">95% CI</span>
                  <p className="font-mono text-quanteon-highlight text-[10px]">
                    [
                    {results.outputs[0].statistics.confidenceInterval.lower.toFixed(
                      3,
                    )}
                    ,{" "}
                    {results.outputs[0].statistics.confidenceInterval.upper.toFixed(
                      3,
                    )}
                    ]
                  </p>
                </div>
                <div>
                  <span className="text-quanteon-text-secondary">Runtime</span>
                  <p className="font-mono text-quanteon-text-secondary">
                    {results.executionTimeMs}ms
                  </p>
                </div>
              </div>
            </div>
          )}

          <div className="pt-2 border-t border-quanteon-border/50 flex items-center justify-between text-xs text-quanteon-text-secondary">
            <span>Created: {formatTimestamp(model.createdAt)}</span>
            <span>Updated: {formatTimestamp(model.updatedAt)}</span>
            <span>v{model.version}</span>
          </div>
        </CardContent>

        {customActions && (
          <div className="px-4 pb-4 pt-0 border-t border-quanteon-border/50">
            {customActions}
          </div>
        )}
      </div>
    );

    const renderDetailed = () => (
      <div className="flex flex-col gap-4">
        <CardHeader
          title={model.name}
          subtitle={model.description}
          action={
            <div className="flex items-center gap-1.5">
              {showFavorite && (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleFavorite?.(experiment.id, !isFavorite);
                  }}
                  className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-warning transition-colors"
                  aria-label={
                    isFavorite ? "Remove from favorites" : "Add to favorites"
                  }
                >
                  <Star
                    className={cn(
                      "h-4 w-4",
                      isFavorite ? "fill-current text-quanteon-warning" : "",
                    )}
                  />
                </button>
              )}
              {showActions && (
                <Dropdown
                  items={dropdownItems}
                  trigger={
                    <DropdownTrigger className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors">
                      <MoreVertical className="h-4 w-4" />
                    </DropdownTrigger>
                  }
                />
              )}
            </div>
          }
        />

        <CardContent className="space-y-4">
          {showTags && tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {tags.map((tag: string) => (
                <Badge
                  key={tag}
                  variant="outline"
                  size="sm"
                  shape="pill"
                  className="cursor-pointer hover:bg-quanteon-primary/10 hover:text-quanteon-primary"
                  onClick={() => onTagClick?.(tag)}
                >
                  <Tag className="h-3 w-3 mr-1" />
                  {tag}
                </Badge>
              ))}
            </div>
          )}

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <MetricRow
              label="Variables"
              value={model.variables.length.toString()}
              icon={<Zap className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Parameters"
              value={model.parameters.length.toString()}
              icon={<Database className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Expressions"
              value={model.expressions.length.toString()}
              icon={<ExternalLink className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Constraints"
              value={model.constraints?.length.toString() || "0"}
              icon={<Clock className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Output Variables"
              value={model.outputVariables.length.toString()}
              icon={<Zap className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Iterations"
              value={formatNumber(
                results?.iterationsCompleted || config.iterations,
              )}
              icon={<Clock className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Sampling"
              value={results?.config.samplingMethod || config.samplingMethod}
              icon={<Database className="h-3.5 w-3.5" />}
            />
            <MetricRow
              label="Confidence"
              value={`${Math.round((results?.config.confidenceLevel || config.confidenceLevel) * 100)}%`}
              icon={<ExternalLink className="h-3.5 w-3.5" />}
            />
          </div>

          <div className="space-y-3">
            <h5 className="text-xs font-semibold text-quanteon-text-secondary uppercase tracking-wider">
              Random Variables
            </h5>
            <div className="space-y-1.5 max-h-48 overflow-y-auto">
              {model.variables.map((v: (typeof model.variables)[0]) => (
                <div
                  key={v.id}
                  className="flex items-center justify-between gap-3 p-2 bg-quanteon-bg-secondary/50 rounded-lg text-xs"
                >
                  <div className="flex items-center gap-2 flex-1 min-w-0">
                    <Badge
                      variant="subtle"
                      size="sm"
                      className="font-mono text-[10px]"
                    >
                      {v.symbol}
                    </Badge>
                    <div className="min-w-0">
                      <p className="font-medium text-quanteon-text-primary truncate">
                        {v.name}
                      </p>
                      <p className="text-quanteon-text-secondary truncate">
                        {v.distribution}(
                        {Object.entries(v.parameters)
                          .map(([k, val]) => `${k}=${val}`)
                          .join(", ")}
                        )
                      </p>
                    </div>
                  </div>
                  {v.description && (
                    <span className="text-quanteon-text-secondary/60 text-[10px] max-w-[200px] truncate">
                      {v.description}
                    </span>
                  )}
                </div>
              ))}
            </div>
          </div>

          {model.expressions.length > 0 && (
            <div className="space-y-3 pt-2 border-t border-quanteon-border/50">
              <h5 className="text-xs font-semibold text-quanteon-text-secondary uppercase tracking-wider">
                Expressions
              </h5>
              <div className="space-y-1.5">
                {model.expressions.map((e: (typeof model.expressions)[0]) => (
                  <div
                    key={e.id}
                    className="flex items-center gap-3 p-2 bg-quanteon-bg-secondary/50 rounded-lg text-xs font-mono"
                  >
                    <Badge variant="subtle" size="sm" className="text-[10px]">
                      {e.symbol}
                    </Badge>
                    <code className="text-quanteon-text-primary flex-1 truncate">
                      {e.formula}
                    </code>
                    {e.description && (
                      <span className="text-quanteon-text-secondary/60 text-[10px] max-w-[200px] truncate">
                        {e.description}
                      </span>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}

          {hasResults && results.outputs.length > 0 && (
            <div className="space-y-3 pt-2 border-t border-quanteon-border/50">
              <h5 className="text-xs font-semibold text-quanteon-text-secondary uppercase tracking-wider">
                Results Summary
              </h5>
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                {results.outputs.map((out: (typeof results.outputs)[0]) => (
                  <div
                    key={out.variableId}
                    className="space-y-1 p-3 bg-quanteon-bg-secondary/50 rounded-lg"
                  >
                    <p className="font-mono text-xs text-quanteon-text-secondary">
                      {out.variableSymbol}
                    </p>
                    <p className="font-bold text-quanteon-text-primary">
                      {out.statistics.mean.toFixed(4)}
                    </p>
                    <p className="text-[10px] text-quanteon-text-secondary">
                      σ {out.statistics.standardDeviation.toFixed(4)}
                    </p>
                    <p className="text-[10px] text-quanteon-highlight">
                      [{out.statistics.confidenceInterval.lower.toFixed(3)},{" "}
                      {out.statistics.confidenceInterval.upper.toFixed(3)}]
                    </p>
                  </div>
                ))}
              </div>
            </div>
          )}

          <div className="pt-2 border-t border-quanteon-border/50 flex flex-wrap items-center justify-between gap-2 text-xs text-quanteon-text-secondary">
            <span>Created: {formatTimestamp(model.createdAt)}</span>
            <span>Updated: {formatTimestamp(model.updatedAt)}</span>
            <span>v{model.version}</span>
            {results && (
              <span className="flex items-center gap-1">
                <StatusBadge status="success" size="sm" />
                <span>
                  Computed {formatTimestamp(results.metadata.timestamp)}
                </span>
              </span>
            )}
          </div>
        </CardContent>

        {customActions && (
          <div className="px-4 pb-4 pt-0 border-t border-quanteon-border/50">
            {customActions}
          </div>
        )}
      </div>
    );

    const content =
      variant === "compact"
        ? renderCompact()
        : variant === "detailed"
          ? renderDetailed()
          : renderDefault();

    return (
      <motion.div
        ref={ref}
        className={cn("group", className)}
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.2 }}
      >
        <Card
          variant="elevated"
          padding="none"
          hoverable={variant !== "compact"}
          {...props}
        >
          {content}
        </Card>
      </motion.div>
    );
  },
);

ExperimentCard.displayName = "ExperimentCard";

export interface ExperimentCardListProps {
  experiments: StoredExperiment[];
  variant?: "default" | "compact" | "detailed";
  showActions?: boolean;
  showTags?: boolean;
  showFavorite?: boolean;
  showStatus?: boolean;
  onRun?: (experiment: StoredExperiment) => void;
  onDuplicate?: (id: string) => void;
  onDelete?: (id: string) => void;
  onExportJson?: (experiment: StoredExperiment) => void;
  onExportCsv?: (experiment: StoredExperiment) => void;
  onExportReport?: (experiment: StoredExperiment) => void;
  onToggleFavorite?: (id: string, isFavorite: boolean) => void;
  onTagClick?: (tag: string) => void;
  onOpenDetail?: (experiment: StoredExperiment) => void;
  emptyMessage?: ReactNode;
  className?: string;
}

export function ExperimentCardList({
  experiments,
  variant = "default",
  showActions = true,
  showTags = true,
  showFavorite = true,
  showStatus = true,
  onRun,
  onDuplicate,
  onDelete,
  onExportJson,
  onExportCsv,
  onExportReport,
  onToggleFavorite,
  onTagClick,
  onOpenDetail,
  emptyMessage = "No experiments found",
  className,
}: ExperimentCardListProps) {
  if (experiments.length === 0) {
    return (
      <div
        className={cn(
          "flex flex-col items-center justify-center py-12 text-center",
          className,
        )}
      >
        <Database className="h-12 w-12 text-quanteon-text-secondary/50 mb-4" />
        <p className="text-quanteon-text-secondary">{emptyMessage}</p>
      </div>
    );
  }

  return (
    <div
      className={cn(
        "grid gap-4",
        variant === "compact"
          ? "grid-cols-1"
          : "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4",
        className,
      )}
    >
      {experiments.map((experiment) => (
        <ExperimentCard
          key={experiment.id}
          experiment={experiment}
          variant={variant}
          showActions={showActions}
          showTags={showTags}
          showFavorite={showFavorite}
          showStatus={showStatus}
          onRun={onRun}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
          onExportJson={onExportJson}
          onExportCsv={onExportCsv}
          onExportReport={onExportReport}
          onToggleFavorite={onToggleFavorite}
          onTagClick={onTagClick}
          onOpenDetail={onOpenDetail}
        />
      ))}
    </div>
  );
}

import { DEFAULT_SIMULATION_CONFIG } from "@quanteon/core";
const config = DEFAULT_SIMULATION_CONFIG;
