/**
 * Experiment History, Management & Comparison Module
 */

import React, { useState, useMemo } from "react";
import { useSimulation } from "../store/SimulationContext";
import {
  History,
  GitCompare,
  Search,
  Plus,
  CheckCircle2,
  Play,
  Clock,
} from "lucide-react";
import type { StoredExperiment } from "../types";
import {
  ExperimentTable,
  QuickActionCard,
  MetricCard,
} from "../components/dashboard";
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
} from "recharts";

export const ExperimentHistoryPage: React.FC = () => {
  const {
    savedExperiments,
    loadExperiment,
    deleteExperiment,
    duplicateExperiment,
    setActiveView,
  } = useSimulation();

  const [searchTerm, setSearchTerm] = useState<string>("");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [isComparing, setIsComparing] = useState<boolean>(false);

  // Filtered experiments
  const filteredExperiments = useMemo(() => {
    const term = searchTerm.toLowerCase();
    return savedExperiments.filter(
      (exp) =>
        exp.model.name.toLowerCase().includes(term) ||
        exp.model.description.toLowerCase().includes(term) ||
        exp.tags.some((t) => t.toLowerCase().includes(term)),
    );
  }, [savedExperiments, searchTerm]);

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((item) => item !== id) : [...prev, id],
    );
  };

  // Export JSON
  const handleExportJSON = (exp: StoredExperiment) => {
    const dataStr =
      "data:text/json;charset=utf-8," +
      encodeURIComponent(JSON.stringify(exp, null, 2));
    const downloadAnchor = document.createElement("a");
    downloadAnchor.setAttribute("href", dataStr);
    downloadAnchor.setAttribute(
      "download",
      `${exp.model.name.replace(/\s+/g, "_")}_quanteon.json`,
    );
    document.body.appendChild(downloadAnchor);
    downloadAnchor.click();
    downloadAnchor.remove();
  };

  // Export CSV
  const handleExportCSV = (exp: StoredExperiment) => {
    const out = exp.results?.outputs[0];
    if (!out || !out.samples || out.samples.length === 0) {
      alert(
        "This experiment has not been executed yet. Run simulation first to export sample data.",
      );
      return;
    }

    let csvContent = "data:text/csv;charset=utf-8,Iteration,Value\n";
    out.samples.forEach((val, idx) => {
      csvContent += `${idx + 1},${val}\n`;
    });

    const encodedUri = encodeURI(csvContent);
    const link = document.createElement("a");
    link.setAttribute("href", encodedUri);
    link.setAttribute(
      "download",
      `${exp.model.name.replace(/\s+/g, "_")}_samples.csv`,
    );
    document.body.appendChild(link);
    link.click();
    link.remove();
  };

  // Export Report (Markdown / HTML Printable)
  const handleExportReport = (exp: StoredExperiment) => {
    const out = exp.results?.outputs[0];
    const reportText = `
# QUANTEON SCIENTIFIC SIMULATION REPORT
Model: ${exp.model.name}
Generated: ${new Date().toLocaleString()}
Reproducible Seed: ${exp.results?.metadata.seed ?? "Random"}
Sampling Method: ${exp.results?.metadata.samplingMethod ?? "monte-carlo"}
Iterations Completed: ${exp.results?.iterationsCompleted ?? 0}
Compute Runtime: ${exp.results?.executionTimeMs ?? 0} ms

--- MODEL FORMULATION ---
Description: ${exp.model.description}
Variables: ${exp.model.variables
      .map(
        (v) =>
          `${v.symbol} ~ ${v.distribution}(${JSON.stringify(v.parameters)})`,
      )
      .join(", ")}
Formulas: ${exp.model.expressions.map((e) => `${e.symbol} = ${e.formula}`).join("; ")}

--- STATISTICAL ESTIMATORS ---
${
  out
    ? `
Sample Count: ${out.statistics.count}
Sample Mean (μ): ${out.statistics.mean.toFixed(5)}
Median (Q2): ${out.statistics.median.toFixed(5)}
Variance (σ²): ${out.statistics.variance.toFixed(5)}
Std Deviation (σ): ${out.statistics.standardDeviation.toFixed(5)}
Standard Error (SE): ${out.statistics.standardError.toFixed(6)}
95% Confidence Interval: [${out.statistics.confidenceInterval.lower.toFixed(5)}, ${out.statistics.confidenceInterval.upper.toFixed(5)}]
Interquartile Range (IQR): ${out.statistics.iqr.toFixed(5)}
Skewness: ${out.statistics.skewness.toFixed(4)}
Kurtosis: ${out.statistics.kurtosis.toFixed(4)}
Min / Max: [${out.statistics.min.toFixed(4)}, ${out.statistics.max.toFixed(4)}]
`
    : "No simulation run data."
}
    `.trim();

    const blob = new Blob([reportText], {
      type: "text/markdown;charset=utf-8",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `${exp.model.name.replace(/\s+/g, "_")}_report.md`;
    document.body.appendChild(link);
    link.click();
    link.remove();
  };

  // Comparison Metrics for selected experiments
  const comparedExperiments = useMemo(
    () => savedExperiments.filter((e) => selectedIds.includes(e.id)),
    [savedExperiments, selectedIds],
  );

  const comparisonChartData = useMemo(
    () =>
      comparedExperiments.map((exp) => {
        const out = exp.results?.outputs[0];
        return {
          name:
            exp.model.name.length > 20
              ? exp.model.name.slice(0, 18) + "..."
              : exp.model.name,
          mean: out ? out.statistics.mean : 0,
          stdDev: out ? out.statistics.standardDeviation : 0,
          iterations: (exp.results?.iterationsCompleted || 10000) / 1000,
        };
      }),
    [comparedExperiments],
  );

  // Transform experiments to table rows
  const experimentTableData = useMemo(
    () =>
      filteredExperiments.map((exp) => ({
        id: exp.id,
        name: exp.model.name,
        description: exp.model.description,
        variables: exp.model.variables.map((v) => v.symbol),
        iterations: exp.results?.iterationsCompleted || 10000,
        primaryOutput: exp.model.outputVariables[0]?.name || "Output",
        mean: exp.results?.outputs[0]?.statistics?.mean ?? null,
        status: exp.results ? ("computed" as const) : ("ready" as const),
        executionTimeMs: exp.results?.executionTimeMs,
        tags: exp.tags,
        createdAt: exp.model.createdAt || Date.now(),
        updatedAt: exp.model.updatedAt || Date.now(),
      })),
    [filteredExperiments],
  );

  // Summary metrics
  const totalExperiments = savedExperiments.length;
  const computedExperiments = savedExperiments.filter((e) => e.results).length;
  const totalIterations = savedExperiments.reduce(
    (sum, e) => sum + (e.results?.iterationsCompleted || 0),
    0,
  );
  const avgExecutionTime =
    computedExperiments > 0
      ? Math.round(
          savedExperiments.reduce(
            (sum, e) => sum + (e.results?.executionTimeMs || 0),
            0,
          ) / computedExperiments,
        )
      : 0;

  return (
    <div className="flex flex-col gap-6 p-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-quanteon-border pb-4">
        <div>
          <div className="flex items-center gap-2">
            <History className="h-5 w-5 text-quanteon-primary" />
            <h1 className="text-xl font-bold text-quanteon-text-primary">
              Experiment History & Model Storage
            </h1>
          </div>
          <p className="text-xs text-quanteon-text-secondary mt-1">
            Reproducible simulation artifacts, parameters, execution metadata,
            and comparative analysis.
          </p>
        </div>

        <div className="flex items-center gap-3">
          {/* Quick Actions */}
          <QuickActionCard
            icon={Plus}
            title="New Experiment"
            description="Create from scratch"
            color="primary"
            size="sm"
            onClick={() => {
              setActiveView("studio");
            }}
          />
          {selectedIds.length >= 2 && (
            <QuickActionCard
              icon={GitCompare}
              title={
                isComparing
                  ? "Close Comparison"
                  : `Compare (${selectedIds.length})`
              }
              description="Statistical comparison"
              color="secondary"
              size="sm"
              onClick={() => setIsComparing(!isComparing)}
            />
          )}
          <div className="relative">
            <Search className="h-4 w-4 absolute left-3 top-2.5 text-quanteon-text-secondary" />
            <input
              type="text"
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder="Search experiments..."
              className="rounded-xl bg-quanteon-bg-elevated pl-9 pr-4 py-2 text-xs text-quanteon-text-primary border border-quanteon-border focus:border-quanteon-primary w-56"
            />
          </div>
        </div>
      </div>

      {/* Summary Metrics */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <MetricCard
          value={totalExperiments}
          label="Total Experiments"
          icon={History}
          color="primary"
        />
        <MetricCard
          value={computedExperiments}
          label="Computed"
          icon={CheckCircle2}
          color="secondary"
        />
        <MetricCard
          value={totalIterations.toLocaleString()}
          label="Total Iterations"
          icon={Play}
          color="highlight"
        />
        <MetricCard
          value={`${avgExecutionTime} ms`}
          label="Avg Compute Time"
          icon={Clock}
          color="warning"
        />
      </div>

      {/* Comparison View if toggled */}
      {isComparing && comparedExperiments.length >= 2 && (
        <div className="flex flex-col gap-4 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-secondary/40">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold text-quanteon-text-primary flex items-center gap-2">
              <GitCompare className="h-4 w-4 text-quanteon-secondary" />
              <span>Multi-Experiment Statistical Comparison</span>
            </h3>
            <span className="text-xs text-quanteon-text-secondary">
              Comparing {comparedExperiments.length} simulation runs
            </span>
          </div>

          <div className="h-64 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart
                data={comparisonChartData}
                margin={{ top: 10, right: 30, left: 10, bottom: 20 }}
              >
                <CartesianGrid
                  strokeDasharray="3 3"
                  stroke="#253247"
                  opacity={0.6}
                />
                <XAxis
                  dataKey="name"
                  stroke="#91A0B5"
                  tick={{ fill: "#91A0B5", fontSize: 11 }}
                />
                <YAxis
                  stroke="#91A0B5"
                  tick={{ fill: "#91A0B5", fontSize: 11 }}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: "#141C2A",
                    borderColor: "#253247",
                    borderRadius: "8px",
                    color: "#EDF2FA",
                    fontSize: "12px",
                  }}
                />
                <Legend
                  wrapperStyle={{ fontSize: "12px", paddingTop: "10px" }}
                />
                <Bar
                  dataKey="mean"
                  name="Sample Mean (μ)"
                  fill="#6C8CFF"
                  radius={[3, 3, 0, 0]}
                />
                <Bar
                  dataKey="stdDev"
                  name="Std Dev (σ)"
                  fill="#32D6C0"
                  radius={[3, 3, 0, 0]}
                />
              </BarChart>
            </ResponsiveContainer>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs text-quanteon-text-secondary">
              <thead className="border-b border-quanteon-border bg-quanteon-bg/60 text-quanteon-text-primary">
                <tr>
                  <th className="py-2 px-3">Model</th>
                  <th className="py-2 px-3">Mean</th>
                  <th className="py-2 px-3">Median</th>
                  <th className="py-2 px-3">Std Dev</th>
                  <th className="py-2 px-3">95% Conf Interval</th>
                  <th className="py-2 px-3">Seed</th>
                  <th className="py-2 px-3">Compute Time</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-quanteon-border/60">
                {comparedExperiments.map((exp) => {
                  const out = exp.results?.outputs[0];
                  return (
                    <tr key={exp.id}>
                      <td className="py-2.5 px-3 font-semibold text-quanteon-text-primary">
                        {exp.model.name}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-quanteon-primary">
                        {out ? out.statistics.mean.toFixed(4) : "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-quanteon-secondary">
                        {out ? out.statistics.median.toFixed(4) : "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono">
                        {out
                          ? out.statistics.standardDeviation.toFixed(4)
                          : "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono text-quanteon-highlight">
                        {out
                          ? `[${out.statistics.confidenceInterval.lower.toFixed(3)}, ${out.statistics.confidenceInterval.upper.toFixed(3)}]`
                          : "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono">
                        {exp.results?.metadata.seed ?? "—"}
                      </td>
                      <td className="py-2.5 px-3 font-mono">
                        {exp.results?.executionTimeMs
                          ? `${exp.results.executionTimeMs}ms`
                          : "—"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Experiments Table */}
      <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border">
        <ExperimentTable
          data={experimentTableData}
          onRowClick={(row) => {
            const exp = savedExperiments.find((e) => e.id === row.id);
            if (exp) {
              loadExperiment(exp);
              setActiveView("studio");
            }
          }}
          onAction={(action, row) => {
            const exp = savedExperiments.find((e) => e.id === row.id);
            if (!exp) return;
            switch (action) {
              case "view":
                loadExperiment(exp);
                setActiveView("studio");
                break;
              case "duplicate":
                duplicateExperiment(exp.id);
                break;
              case "export":
                handleExportJSON(exp);
                break;
              case "delete":
                deleteExperiment(exp.id);
                break;
            }
          }}
          searchable={true}
          sortable={true}
          selectable={true}
          pageSize={10}
        />
      </div>
    </div>
  );
};
