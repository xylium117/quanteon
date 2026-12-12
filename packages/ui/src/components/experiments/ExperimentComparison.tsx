import React, { forwardRef, useMemo, useState, type ReactNode } from "react";
import { cn } from "@/utils/cn";
import {
  ChevronLeft,
  ChevronRight,
  X,
  Maximize2,
  Minimize2,
  Copy,
  Download,
  BarChart2,
  Table as TableIcon,
  Layers,
  AlertTriangle,
  CheckCircle,
} from "lucide-react";
import type {
  StoredExperiment,
  ExperimentModel,
  OutputResults,
  DescriptiveStatistics,
} from "@quanteon/core";
import {
  Card,
  CardHeader,
  CardContent,
  CardFooter,
  Tabs,
  Badge,
  StatusBadge,
  Button,
  Table,
  type Column,
  type SortDirection,
  Tooltip,
  Modal,
  Dropdown,
  DropdownTrigger,
  DropdownItem,
  Select,
  type SelectOption,
} from "@/components/ui";

interface ComparisonMetric {
  label: string;
  key: string;
  format?: (value: any) => string;
}

const COMPARISON_METRICS: ComparisonMetric[] = [
  { label: "Variable", key: "variableSymbol" },
  { label: "Mean", key: "mean", format: (v) => v.toFixed(6) },
  { label: "Median", key: "median", format: (v) => v.toFixed(6) },
  { label: "Std Dev", key: "standardDeviation", format: (v) => v.toFixed(6) },
  { label: "Variance", key: "variance", format: (v) => v.toExponential(4) },
  { label: "Min", key: "min", format: (v) => v.toFixed(6) },
  { label: "Max", key: "max", format: (v) => v.toFixed(6) },
  { label: "Skewness", key: "skewness", format: (v) => v.toFixed(4) },
  { label: "Kurtosis", key: "kurtosis", format: (v) => v.toFixed(4) },
  { label: "Q1", key: "q1", format: (v) => v.toFixed(6) },
  { label: "Q3", key: "q3", format: (v) => v.toFixed(6) },
  { label: "IQR", key: "iqr", format: (v) => v.toFixed(6) },
  {
    label: "Std Error",
    key: "standardError",
    format: (v) => v.toExponential(4),
  },
  {
    label: "CI Lower",
    key: "confidenceInterval",
    format: (v: any) => v.lower.toFixed(6),
  },
  {
    label: "CI Upper",
    key: "confidenceInterval",
    format: (v: any) => v.upper.toFixed(6),
  },
];

const VARIABLE_COMPARISON_METRICS: ComparisonMetric[] = [
  { label: "Metric", key: "metric" },
  { label: "Value", key: "value" },
];

export interface ExperimentComparisonProps {
  experiments: StoredExperiment[];
  onClose?: () => void;
  onExport?: (format: "csv" | "json" | "markdown") => void;
  className?: string;
}

export const ExperimentComparison = forwardRef<
  HTMLDivElement,
  ExperimentComparisonProps
>(({ experiments, onClose, onExport, className }, ref) => {
  const [activeTab, setActiveTab] = useState<
    "metrics" | "distributions" | "model" | "config"
  >("metrics");
  const [selectedOutputIndex, setSelectedOutputIndex] = useState(0);
  const [expandedExperiment, setExpandedExperiment] = useState<string | null>(
    null,
  );
  const [sortColumn, setSortColumn] = useState<string>("metric");
  const [sortDirection, setSortDirection] = useState<SortDirection>("asc");

  const experimentsWithResults = experiments.filter((e) => e.results);
  const hasResults = experimentsWithResults.length > 0;

  const allOutputVariables = useMemo(() => {
    const outputs = new Map<
      string,
      { experimentId: string; output: OutputResults }
    >();
    experimentsWithResults.forEach((exp) => {
      exp.results?.outputs.forEach((out) => {
        const key = `${exp.id}:${out.variableId}`;
        if (!outputs.has(key)) {
          outputs.set(key, { experimentId: exp.id, output: out });
        }
      });
    });
    return Array.from(outputs.values());
  }, [experimentsWithResults]);

  const selectedOutput =
    allOutputVariables[selectedOutputIndex] || allOutputVariables[0];

  const comparisonTableData = useMemo(() => {
    if (!selectedOutput) return [];

    const rows: Record<string, any>[] = [];
    const metrics = COMPARISON_METRICS;

    metrics.forEach((metric) => {
      const row: Record<string, any> = { metric: metric.label };

      experimentsWithResults.forEach((exp) => {
        const output = exp.results?.outputs.find(
          (o) => o.variableId === selectedOutput.output.variableId,
        );
        if (output) {
          let value: any;
          if (metric.key === "variableSymbol") {
            value = output.variableSymbol;
          } else if (metric.key === "confidenceInterval") {
            value = output.statistics.confidenceInterval;
          } else {
            value =
              output.statistics[metric.key as keyof DescriptiveStatistics];
          }
          row[exp.id] = metric.format ? metric.format(value) : value;
        } else {
          row[exp.id] = "—";
        }
      });

      rows.push(row);
    });

    return rows;
  }, [experimentsWithResults, selectedOutput]);

  const modelComparisonData = useMemo(() => {
    const rows: Record<string, any>[] = [];

    const aspects = [
      { label: "Name", key: "name", accessor: (m: ExperimentModel) => m.name },
      {
        label: "Description",
        key: "description",
        accessor: (m: ExperimentModel) => m.description || "—",
      },
      {
        label: "Variables",
        key: "variables",
        accessor: (m: ExperimentModel) => m.variables.length,
      },
      {
        label: "Parameters",
        key: "parameters",
        accessor: (m: ExperimentModel) => m.parameters.length,
      },
      {
        label: "Expressions",
        key: "expressions",
        accessor: (m: ExperimentModel) => m.expressions.length,
      },
      {
        label: "Output Variables",
        key: "outputs",
        accessor: (m: ExperimentModel) => m.outputVariables.length,
      },
      {
        label: "Constraints",
        key: "constraints",
        accessor: (m: ExperimentModel) => m.constraints?.length || 0,
      },
      {
        label: "Tags",
        key: "tags",
        accessor: (m: ExperimentModel) => m.tags?.join(", ") || "—",
      },
      {
        label: "Version",
        key: "version",
        accessor: (m: ExperimentModel) => `v${m.version}`,
      },
      {
        label: "Created",
        key: "createdAt",
        accessor: (m: ExperimentModel) =>
          new Date(m.createdAt).toLocaleDateString(),
      },
      {
        label: "Updated",
        key: "updatedAt",
        accessor: (m: ExperimentModel) =>
          new Date(m.updatedAt).toLocaleDateString(),
      },
    ];

    aspects.forEach((aspect) => {
      const row: Record<string, any> = { metric: aspect.label };
      experiments.forEach((exp) => {
        row[exp.id] = aspect.accessor(exp.model);
      });
      rows.push(row);
    });

    return rows;
  }, [experiments]);

  const configComparisonData = useMemo(() => {
    const rows: Record<string, any>[] = [];

    const configs = experiments.map(
      (e) =>
        e.model.defaultSimulationConfig || {
          iterations: 10000,
          seed: null,
          samplingMethod: "monte-carlo" as const,
          confidenceLevel: 0.95,
          batchSize: 1000,
          executionMode: "worker" as const,
        },
    );

    const aspects = [
      {
        label: "Iterations",
        key: "iterations",
        accessor: (c: any) => c.iterations.toLocaleString(),
      },
      { label: "Seed", key: "seed", accessor: (c: any) => c.seed ?? "Auto" },
      {
        label: "Sampling Method",
        key: "samplingMethod",
        accessor: (c: any) => c.samplingMethod,
      },
      {
        label: "Confidence Level",
        key: "confidenceLevel",
        accessor: (c: any) => `${(c.confidenceLevel * 100).toFixed(0)}%`,
      },
      {
        label: "Batch Size",
        key: "batchSize",
        accessor: (c: any) => c.batchSize.toLocaleString(),
      },
      {
        label: "Execution Mode",
        key: "executionMode",
        accessor: (c: any) => c.executionMode,
      },
    ];

    aspects.forEach((aspect) => {
      const row: Record<string, any> = { metric: aspect.label };
      configs.forEach((c, idx) => {
        row[experiments[idx].id] = aspect.accessor(c);
      });
      rows.push(row);
    });

    return rows;
  }, [experiments]);

  const comparisonColumns = useMemo((): Column<Record<string, any>>[] => {
    const cols: Column<Record<string, any>>[] = [
      {
        key: "metric",
        header:
          activeTab === "metrics"
            ? "Statistic"
            : activeTab === "model"
              ? "Property"
              : "Config",
        minWidth: 200,
        accessor: (row) => row.metric,
        sortable: true,
      },
    ];

    experiments.forEach((exp) => {
      cols.push({
        key: exp.id,
        header: (
          <div className="flex items-center gap-1.5">
            <span className="font-medium truncate max-w-[120px]">
              {exp.model.name}
            </span>
            <StatusBadge
              status={exp.results ? "success" : "idle"}
              size="sm"
              label={exp.results ? "Computed" : "Saved"}
            />
          </div>
        ),
        minWidth: 140,
        accessor: (row) => row[exp.id],
        align: "center",
        sortable: true,
      });
    });

    return cols;
  }, [experiments, activeTab]);

  if (experiments.length < 2) {
    return (
      <Card variant="elevated" className={cn("max-w-4xl mx-auto", className)}>
        <CardHeader
          title="Experiment Comparison"
          subtitle="Select at least 2 experiments to compare"
        />
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <Layers className="h-12 w-12 text-quanteon-text-secondary/50 mb-4" />
          <p className="text-quanteon-text-secondary mb-4">
            Please select at least 2 experiments from the list to compare their
            results and configurations.
          </p>
          <Button
            variant="secondary"
            onClick={onClose}
            leftIcon={<X className="h-4 w-4" />}
          >
            Close
          </Button>
        </CardContent>
      </Card>
    );
  }

  const handleSort = (column: string, direction: SortDirection) => {
    setSortColumn(column);
    setSortDirection(direction);
  };

  const exportData = () => {
    // Implementation would go here
    onExport?.("csv");
  };

  // Define tabs for the UI Tabs component
  const tabs = [
    {
      value: "metrics",
      label: (
        <span className="flex items-center gap-1.5">
          <BarChart2 className="h-4 w-4" />
          Metrics
        </span>
      ),
      disabled: !hasResults,
    },
    {
      value: "distributions",
      label: (
        <span className="flex items-center gap-1.5">
          <Layers className="h-4 w-4" />
          Distributions
        </span>
      ),
      disabled: !hasResults,
    },
    {
      value: "model",
      label: (
        <span className="flex items-center gap-1.5">
          <TableIcon className="h-4 w-4" />
          Model Structure
        </span>
      ),
    },
    {
      value: "config",
      label: (
        <span className="flex items-center gap-1.5">
          <TableIcon className="h-4 w-4" />
          Configuration
        </span>
      ),
    },
  ];

  const MetricsTabContent = () => (
    <div className="p-4 flex-1 overflow-hidden" style={{ minHeight: 0 }}>
      {!hasResults ? (
        <div className="flex flex-col items-center justify-center h-full text-center">
          <AlertTriangle className="h-12 w-12 text-quanteon-warning/50 mb-4" />
          <h4 className="text-quanteon-text-primary mb-2">
            No Results to Compare
          </h4>
          <p className="text-quanteon-text-secondary max-w-md">
            At least one experiment needs to have simulation results to compare
            metrics. Run the experiments first, then return to comparison.
          </p>
        </div>
      ) : (
        <div className="h-full flex flex-col">
          {allOutputVariables.length > 1 && (
            <div className="flex items-center gap-3 mb-4 p-3 bg-quanteon-bg-secondary/50 rounded-lg border border-quanteon-border/50">
              <label className="text-sm font-medium text-quanteon-text-secondary">
                Output Variable:
              </label>
              <Select
                value={String(selectedOutputIndex)}
                onChange={(value: string | string[] | null) =>
                  setSelectedOutputIndex(Number(value as string))
                }
                options={allOutputVariables.map((o, idx) => ({
                  value: String(idx),
                  label: `${o.output.variableSymbol} (${o.output.variableName}) [${o.experimentId.slice(0, 8)}...]`,
                }))}
                className="w-80"
              />
            </div>
          )}

          <div className="flex-1 overflow-hidden">
            <Table
              columns={comparisonColumns}
              data={comparisonTableData}
              rowKey="metric"
              sortColumn={sortColumn}
              sortDirection={sortDirection}
              onSort={handleSort}
              striped={true}
              hoverable={true}
              compact={true}
              virtualized={true}
              rowHeight={40}
              style={{ height: "100%" }}
              className="h-full"
            />
          </div>
        </div>
      )}
    </div>
  );

  const DistributionsTabContent = () => (
    <div className="p-4 flex-1 overflow-hidden" style={{ minHeight: 0 }}>
      {!hasResults ? (
        <div className="flex flex-col items-center justify-center h-full text-center">
          <AlertTriangle className="h-12 w-12 text-quanteon-warning/50 mb-4" />
          <h4 className="text-quanteon-text-primary mb-2">
            No Results to Compare
          </h4>
          <p className="text-quanteon-text-secondary max-w-md">
            Run experiments to generate distributions for comparison.
          </p>
        </div>
      ) : (
        <div className="h-full grid grid-cols-1 lg:grid-cols-2 gap-4 overflow-y-auto">
          {experimentsWithResults.map((exp) => (
            <Card
              key={exp.id}
              variant="bordered"
              className="flex flex-col h-fit"
            >
              <CardHeader
                title={exp.model.name}
                subtitle={`${exp.results?.outputs.length || 0} output(s) • ${exp.results?.iterationsCompleted?.toLocaleString() || 0} iterations`}
                className="pb-2"
              />
              <CardContent className="flex-1 overflow-hidden p-0">
                <div className="h-[300px] flex items-center justify-center bg-quanteon-bg-secondary/30">
                  <p className="text-quanteon-text-secondary text-sm">
                    Distribution overlay chart would render here for experiment{" "}
                    {exp.model.name}
                  </p>
                </div>
              </CardContent>
              <CardFooter className="pt-2">
                <div className="flex flex-wrap gap-1.5">
                  {exp.results?.outputs.slice(0, 3).map((out) => (
                    <Badge
                      key={out.variableId}
                      variant="subtle"
                      size="sm"
                      className="font-mono text-[10px]"
                    >
                      {out.variableSymbol}
                    </Badge>
                  ))}
                  {(exp.results?.outputs.length || 0) > 3 && (
                    <Badge variant="outline" size="sm" className="text-[10px]">
                      +{(exp.results?.outputs.length || 0) - 3} more
                    </Badge>
                  )}
                </div>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}
    </div>
  );

  const ModelTabContent = () => (
    <div className="p-4 flex-1 overflow-hidden" style={{ minHeight: 0 }}>
      <div className="h-full overflow-hidden">
        <Table
          columns={comparisonColumns}
          data={modelComparisonData}
          rowKey="metric"
          sortColumn={sortColumn}
          sortDirection={sortDirection}
          onSort={handleSort}
          striped={true}
          hoverable={true}
          compact={true}
          virtualized={true}
          rowHeight={40}
          style={{ height: "100%" }}
          className="h-full"
        />
      </div>
    </div>
  );

  const ConfigTabContent = () => (
    <div className="p-4 flex-1 overflow-hidden" style={{ minHeight: 0 }}>
      <div className="h-full overflow-hidden">
        <Table
          columns={comparisonColumns}
          data={configComparisonData}
          rowKey="metric"
          sortColumn={sortColumn}
          sortDirection={sortDirection}
          onSort={handleSort}
          striped={true}
          hoverable={true}
          compact={true}
          virtualized={true}
          rowHeight={40}
          style={{ height: "100%" }}
          className="h-full"
        />
      </div>
    </div>
  );

  return (
    <Card
      variant="elevated"
      className={cn("max-w-[95vw] mx-auto", className)}
      style={{ maxHeight: "90vh", display: "flex", flexDirection: "column" }}
    >
      <CardHeader
        title="Experiment Comparison"
        subtitle={
          experimentsWithResults.length === experiments.length
            ? `Comparing ${experiments.length} experiments with results`
            : `Comparing ${experiments.length} experiments (${experimentsWithResults.length} with results)`
        }
        action={
          <div className="flex items-center gap-2">
            <Dropdown
              items={[
                {
                  label: "Export CSV",
                  icon: <Download className="h-4 w-4" />,
                  onClick: () => onExport?.("csv"),
                },
                {
                  label: "Export JSON",
                  icon: <Download className="h-4 w-4" />,
                  onClick: () => onExport?.("json"),
                },
                {
                  label: "Export Markdown",
                  icon: <Download className="h-4 w-4" />,
                  onClick: () => onExport?.("markdown"),
                },
                { label: "", divider: true },
                {
                  label: "Close",
                  icon: <X className="h-4 w-4" />,
                  onClick: onClose,
                },
              ]}
              trigger={
                <DropdownTrigger className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary">
                  <Download className="h-4 w-4" />
                </DropdownTrigger>
              }
            />
            {onClose && (
              <button
                type="button"
                onClick={onClose}
                className="p-1.5 rounded text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary"
                aria-label="Close comparison"
              >
                <X className="h-4 w-4" />
              </button>
            )}
          </div>
        }
      />

      <Tabs
        tabs={tabs}
        value={activeTab}
        onChange={(value: string) =>
          setActiveTab(
            value as "metrics" | "distributions" | "model" | "config",
          )
        }
        className="border-b border-quanteon-border flex-shrink-0"
      >
        <div style={{ display: "none" }} />
      </Tabs>

      <div className="flex-1 overflow-hidden" style={{ minHeight: 0 }}>
        {activeTab === "metrics" && <MetricsTabContent />}
        {activeTab === "distributions" && <DistributionsTabContent />}
        {activeTab === "model" && <ModelTabContent />}
        {activeTab === "config" && <ConfigTabContent />}
      </div>
    </Card>
  );
});

ExperimentComparison.displayName = "ExperimentComparison";
