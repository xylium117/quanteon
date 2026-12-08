/**
 * Simulation Studio - Core Interactive Laboratory
 */

import React, { useState, useMemo } from "react";
import {
  Play,
  Pause,
  RotateCcw,
  Square,
  Plus,
  Trash2,
  Settings2,
  Sliders,
  Layers,
  BarChart2,
  Sigma,
  Sparkles,
  TrendingUp,
  HelpCircle,
  Code2,
  Info,
  CheckCircle2,
  ChevronRight,
  FlaskConical,
  Save,
  Copy,
  Download,
  Zap,
  X,
} from "lucide-react";
import { useSimulation } from "../store/SimulationContext";
import {
  ALL_DISTRIBUTIONS,
  getDistribution,
  validateDistributionParameters,
} from "../distributions";
import { SAMPLING_METHODS_INFO } from "../sampling/strategies";
import {
  HistogramChart,
  DensityChart,
  CDFChart,
  ConvergenceChart,
  QQPlotChart,
  ScatterPlotChart,
  BoxPlotChart,
} from "../components/charts";
import { MetricCard, QuickActionCard } from "../components/dashboard";
import { Slider, NumberInput } from "../components/ui";
import type {
  RandomVariable,
  DeterministicParameter,
  Expression,
  SamplingMethod,
} from "../types";

type VisualizationTab =
  | "histogram"
  | "density"
  | "cdf"
  | "convergence"
  | "qq"
  | "scatter"
  | "boxplot";

export const SimulationStudioPage: React.FC = () => {
  const {
    model,
    updateModel,
    config,
    updateConfig,
    status,
    results,
    runSimulation,
    pauseSimulation,
    resumeSimulation,
    cancelSimulation,
    resetSimulation,
    saveCurrentExperiment,
  } = useSimulation();

  const [activeTab, setActiveTab] = useState<VisualizationTab>("histogram");
  const [selectedOutputIndex, setSelectedOutputIndex] = useState<number>(0);
  const [selectedVariableId, setSelectedVariableId] = useState<string | null>(
    model.variables[0]?.id || null,
  );

  // Active Output Results
  const activeOutput =
    results?.outputs[selectedOutputIndex] || results?.outputs[0];

  // Active Random Variable for Left Panel Editor
  const activeVar =
    model.variables.find((v) => v.id === selectedVariableId) ||
    model.variables[0];
  const activeDistDef = activeVar
    ? getDistribution(activeVar.distribution)
    : null;

  // Handler: Add new random variable
  const handleAddVariable = () => {
    const nextIdx = model.variables.length + 1;
    const newVar: RandomVariable = {
      id: `var-${Date.now()}`,
      name: `Variable ${nextIdx}`,
      symbol: `x${nextIdx}`,
      distribution: "normal",
      parameters: { mean: 0, stdDev: 1 },
      description: "New stochastic variable",
    };
    updateModel((m) => ({
      ...m,
      variables: [...m.variables, newVar],
    }));
    setSelectedVariableId(newVar.id);
  };

  // Handler: Delete random variable
  const handleDeleteVariable = (id: string) => {
    if (model.variables.length <= 1) return; // Keep at least one
    updateModel((m) => ({
      ...m,
      variables: m.variables.filter((v) => v.id !== id),
    }));
    if (selectedVariableId === id) {
      setSelectedVariableId(model.variables[0].id);
    }
  };

  // Handler: Update variable distribution
  const handleDistributionChange = (distType: any) => {
    if (!activeVar) return;
    const distDef = getDistribution(distType);
    const defaultParams: Record<string, number> = {};
    for (const p of distDef.parameters) {
      if (typeof p.defaultValue === "number") {
        defaultParams[p.name] = p.defaultValue;
      }
    }

    updateModel((m) => ({
      ...m,
      variables: m.variables.map((v) =>
        v.id === activeVar.id
          ? { ...v, distribution: distType, parameters: defaultParams }
          : v,
      ),
    }));
  };

  // Handler: Update variable parameter
  const handleParameterChange = (paramName: string, value: number) => {
    if (!activeVar) return;
    updateModel((m) => ({
      ...m,
      variables: m.variables.map((v) =>
        v.id === activeVar.id
          ? {
              ...v,
              parameters: {
                ...v.parameters,
                [paramName]: value,
              },
            }
          : v,
      ),
    }));
  };

  // Handler: Update formula expression
  const handleFormulaChange = (exprId: string, formula: string) => {
    updateModel((m) => ({
      ...m,
      expressions: m.expressions.map((e) =>
        e.id === exprId ? { ...e, formula } : e,
      ),
    }));
  };

  // Prepare CDF points for CDF tab
  const cdfPoints = useMemo(() => {
    if (
      !activeOutput ||
      !activeOutput.samples ||
      activeOutput.samples.length === 0
    )
      return [];
    const sorted = [...activeOutput.samples].sort((a, b) => a - b);
    const n = sorted.length;
    const numPoints = Math.min(n, 150);
    const step = Math.max(1, Math.floor(n / numPoints));
    const pts = [];

    for (let i = 0; i < n; i += step) {
      pts.push({
        x: sorted[i],
        empirical: (i + 1) / n,
      });
    }
    return pts;
  }, [activeOutput]);

  // Prepare Density series
  const densitySeries = useMemo(() => {
    if (!activeOutput || !activeOutput.histogram) return [];
    const { bins, density } = activeOutput.histogram;
    const empiricalPts = bins.map((b, i) => ({ x: b, y: density[i] }));

    return [
      {
        id: "empirical",
        name: "Empirical Density",
        data: empiricalPts,
        color: "#6C8CFF",
        showArea: true,
      },
    ];
  }, [activeOutput]);

  const isRunning = status.state === "running";
  const isPaused = status.state === "paused";

  return (
    <div className="flex flex-col lg:flex-row h-[calc(100vh-3.5rem)] w-full overflow-hidden bg-quanteon-bg">
      {/* ========================================================================= */}
      {/* LEFT PANEL: Variables, Parameters, Distributions */}
      {/* ========================================================================= */}
      <aside className="w-full lg:w-80 border-r border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto">
        <div className="p-4 border-b border-quanteon-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sliders className="h-4 w-4 text-quanteon-primary" />
            <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
              Variables & Inputs
            </h2>
          </div>
          <button
            type="button"
            onClick={handleAddVariable}
            className="flex items-center gap-1 rounded bg-quanteon-primary/10 text-quanteon-primary px-2 py-1 text-xs hover:bg-quanteon-primary hover:text-quanteon-bg transition-colors"
          >
            <Plus className="h-3 w-3" />
            <span>Add</span>
          </button>
        </div>

        {/* Variables List */}
        <div className="p-3 flex flex-col gap-1.5 border-b border-quanteon-border">
          <span className="text-[11px] font-semibold text-quanteon-text-secondary uppercase px-1">
            Random Variables ({model.variables.length})
          </span>
          {model.variables.map((v) => {
            const isSelected = v.id === activeVar?.id;
            return (
              <div
                key={v.id}
                onClick={() => setSelectedVariableId(v.id)}
                className={`flex items-center justify-between p-2 rounded-lg cursor-pointer border text-xs transition-all ${
                  isSelected
                    ? "bg-quanteon-primary/15 border-quanteon-primary/40 text-quanteon-text-primary font-medium"
                    : "bg-quanteon-bg-elevated/60 border-quanteon-border hover:bg-quanteon-bg-elevated text-quanteon-text-secondary"
                }`}
              >
                <div className="flex items-center gap-2 truncate">
                  <span className="font-mono font-bold text-quanteon-primary text-[11px] bg-quanteon-bg px-1.5 py-0.5 rounded border border-quanteon-border">
                    {v.symbol}
                  </span>
                  <span className="truncate">{v.name}</span>
                </div>
                <div className="flex items-center gap-1">
                  <span className="text-[10px] capitalize opacity-70">
                    {v.distribution}
                  </span>
                  {model.variables.length > 1 && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleDeleteVariable(v.id);
                      }}
                      className="p-1 hover:text-quanteon-error transition-colors"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>

        {/* Active Variable Parameter Editor */}
        {activeVar && activeDistDef && (
          <div className="p-4 flex flex-col gap-4">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-semibold text-quanteon-text-primary">
                Variable Symbol & Name
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={activeVar.symbol}
                  onChange={(e) =>
                    updateModel((m) => ({
                      ...m,
                      variables: m.variables.map((v) =>
                        v.id === activeVar.id
                          ? { ...v, symbol: e.target.value }
                          : v,
                      ),
                    }))
                  }
                  className="w-16 rounded bg-quanteon-bg px-2 py-1.5 text-xs font-mono text-quanteon-primary border border-quanteon-border text-center"
                  placeholder="sym"
                />
                <input
                  type="text"
                  value={activeVar.name}
                  onChange={(e) =>
                    updateModel((m) => ({
                      ...m,
                      variables: m.variables.map((v) =>
                        v.id === activeVar.id
                          ? { ...v, name: e.target.value }
                          : v,
                      ),
                    }))
                  }
                  className="flex-1 rounded bg-quanteon-bg px-2.5 py-1.5 text-xs text-quanteon-text-primary border border-quanteon-border"
                  placeholder="Variable name"
                />
              </div>
            </div>

            {/* Distribution Selection */}
            <div className="flex flex-col gap-1">
              <label className="text-xs font-semibold text-quanteon-text-primary">
                Probability Distribution
              </label>
              <select
                value={activeVar.distribution}
                onChange={(e) => handleDistributionChange(e.target.value)}
                className="rounded bg-quanteon-bg px-2.5 py-1.5 text-xs text-quanteon-text-primary border border-quanteon-border font-medium focus:border-quanteon-primary"
              >
                <optgroup label="Continuous">
                  {ALL_DISTRIBUTIONS.filter(
                    (d) => d.category === "continuous",
                  ).map((d) => (
                    <option key={d.type} value={d.type}>
                      {d.name}
                    </option>
                  ))}
                </optgroup>
                <optgroup label="Discrete">
                  {ALL_DISTRIBUTIONS.filter(
                    (d) => d.category === "discrete",
                  ).map((d) => (
                    <option key={d.type} value={d.type}>
                      {d.name}
                    </option>
                  ))}
                </optgroup>
              </select>
              <p className="text-[11px] text-quanteon-text-secondary mt-0.5">
                {activeDistDef.description}
              </p>
            </div>

            {/* Parameters Sliders / Numeric Inputs */}
            <div className="flex flex-col gap-3 border-t border-quanteon-border pt-3">
              <span className="text-xs font-semibold text-quanteon-text-primary">
                Parameters
              </span>
              {activeDistDef.parameters.map((p) => {
                const currentVal =
                  activeVar.parameters[p.name] ?? p.defaultValue;
                const isNum = typeof currentVal === "number";

                return (
                  <div key={p.name} className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between text-xs">
                      <span className="text-quanteon-text-secondary">
                        {p.label}
                      </span>
                      <span className="font-mono text-quanteon-primary font-bold">
                        {isNum ? currentVal : JSON.stringify(currentVal)}
                      </span>
                    </div>

                    {isNum && (
                      <div className="flex items-center gap-2">
                        <Slider
                          min={p.min ?? (currentVal > 10 ? 0 : -20)}
                          max={
                            p.max ?? (currentVal > 10 ? currentVal * 2.5 : 20)
                          }
                          step={
                            p.step ??
                            (Number.isInteger(p.defaultValue) ? 1 : 0.05)
                          }
                          value={currentVal}
                          onChange={(v) =>
                            handleParameterChange(p.name, v as number)
                          }
                          size="sm"
                          showTooltip
                          marks={[
                            {
                              value: p.min ?? (currentVal > 10 ? 0 : -20),
                              label: "Min",
                            },
                            {
                              value:
                                p.max ??
                                (currentVal > 10 ? currentVal * 2.5 : 20),
                              label: "Max",
                            },
                          ]}
                          className="flex-1"
                        />
                        <NumberInput
                          value={currentVal}
                          onChange={(v) =>
                            v !== null && handleParameterChange(p.name, v)
                          }
                          step={p.step ?? 0.1}
                          min={p.min ?? (currentVal > 10 ? 0 : -20)}
                          max={
                            p.max ?? (currentVal > 10 ? currentVal * 2.5 : 20)
                          }
                          precision={
                            p.step
                              ? Math.max(0, -Math.floor(Math.log10(p.step)))
                              : 2
                          }
                          size="sm"
                          variant="compact"
                          showControls
                          controlPosition="inline"
                          className="w-20"
                        />
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            {/* Deterministic Constants */}
            <div className="flex flex-col gap-2 border-t border-quanteon-border pt-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-quanteon-text-primary">
                  Deterministic Constants
                </span>
                <button
                  type="button"
                  onClick={() =>
                    updateModel((m) => ({
                      ...m,
                      parameters: [
                        ...m.parameters,
                        {
                          id: `p-${Date.now()}`,
                          name: `Param ${m.parameters.length + 1}`,
                          symbol: `c${m.parameters.length + 1}`,
                          value: 10,
                        },
                      ],
                    }))
                  }
                  className="text-[10px] text-quanteon-primary hover:underline"
                >
                  + Add
                </button>
              </div>

              {model.parameters.map((p) => (
                <div key={p.id} className="flex items-center gap-2 text-xs">
                  <span className="font-mono text-quanteon-secondary text-[11px] w-12 truncate">
                    {p.symbol}
                  </span>
                  <input
                    type="number"
                    value={p.value}
                    onChange={(e) =>
                      updateModel((m) => ({
                        ...m,
                        parameters: m.parameters.map((param) =>
                          param.id === p.id
                            ? {
                                ...param,
                                value: parseFloat(e.target.value) || 0,
                              }
                            : param,
                        ),
                      }))
                    }
                    className="w-20 rounded bg-quanteon-bg px-2 py-1 text-xs font-mono text-right text-quanteon-text-primary border border-quanteon-border"
                  />
                  <span className="text-[11px] text-quanteon-text-secondary truncate flex-1">
                    {p.name}
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      updateModel((m) => ({
                        ...m,
                        parameters: m.parameters.filter(
                          (param) => param.id !== p.id,
                        ),
                      }))
                    }
                    className="text-quanteon-text-secondary hover:text-quanteon-error"
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}
      </aside>

      {/* ========================================================================= */}
      {/* CENTER PANEL: Model Expressions, Tabs, Visualizations */}
      {/* ========================================================================= */}
      <main className="flex-1 flex flex-col h-full overflow-y-auto">
        {/* Model Equation Editor Bar */}
        <div className="p-4 border-b border-quanteon-border bg-quanteon-bg-elevated/40 flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Code2 className="h-4 w-4 text-quanteon-highlight" />
              <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
                Mathematical Model Equations
              </h3>
            </div>
            <span className="text-[11px] text-quanteon-text-secondary">
              Safe recursive-descent evaluation
            </span>
          </div>

          <div className="flex flex-col gap-2">
            {model.expressions.map((expr) => (
              <div
                key={expr.id}
                className="flex items-center gap-2 bg-quanteon-bg p-2 rounded-lg border border-quanteon-border"
              >
                <span className="font-mono font-bold text-quanteon-highlight text-xs px-2 py-1 bg-quanteon-bg-elevated rounded">
                  {expr.symbol}
                </span>
                <span className="text-quanteon-text-secondary font-mono text-xs">
                  =
                </span>
                <input
                  type="text"
                  value={expr.formula}
                  onChange={(e) => handleFormulaChange(expr.id, e.target.value)}
                  className="flex-1 bg-transparent text-xs font-mono text-quanteon-text-primary focus:outline-none"
                  placeholder="e.g. Price * Demand - FixedCost"
                />
                <span className="text-[11px] text-quanteon-text-secondary px-2">
                  {expr.name}
                </span>
              </div>
            ))}
          </div>
        </div>

        {/* Studio Metrics Overview */}
        <div className="px-4 py-3 grid grid-cols-2 md:grid-cols-3 lg:grid-cols-3 gap-3 bg-quanteon-bg-elevated/40 border-b border-quanteon-border">
          <MetricCard
            value={model.variables.length}
            label="Random Variables"
            icon={Sigma}
            color="primary"
            size="sm"
            className="min-w-0"
          />
          <MetricCard
            value={model.expressions.length}
            label="Output Expressions"
            icon={Code2}
            color="secondary"
            size="sm"
            className="min-w-0"
          />
          <MetricCard
            value={model.parameters.length}
            label="Deterministic Params"
            icon={Sliders}
            color="highlight"
            size="sm"
            className="min-w-0"
          />
          <MetricCard
            value={config.iterations.toLocaleString()}
            label="Iterations (N)"
            icon={Zap}
            color="warning"
            size="sm"
            className="min-w-0"
          />
          <MetricCard
            value={config.samplingMethod
              .replace(/-/g, " ")
              .replace(/\b\w/g, (c) => c.toUpperCase())}
            label="Sampling Method"
            icon={Layers}
            color="error"
            size="sm"
            className="min-w-0"
          />
          <MetricCard
            value={
              status.state === "running"
                ? "Running"
                : status.state === "paused"
                  ? "Paused"
                  : status.state === "completed"
                    ? "Complete"
                    : "Ready"
            }
            label="Simulation Status"
            icon={isRunning ? Play : isPaused ? Pause : Sparkles}
            color={
              isRunning
                ? "success"
                : isPaused
                  ? "warning"
                  : status.state === "completed"
                    ? "primary"
                    : "secondary"
            }
            size="sm"
            className="min-w-0"
          />
        </div>

        {/* Live Simulation Progress Indicator */}
        {isRunning && (
          <div className="bg-quanteon-primary/10 border-b border-quanteon-primary/30 p-2.5 px-4 flex items-center justify-between text-xs">
            <div className="flex items-center gap-2">
              <span className="h-2 w-2 rounded-full bg-quanteon-primary animate-ping" />
              <span className="text-quanteon-primary font-medium">
                Executing Monte Carlo simulation...
              </span>
            </div>
            <div className="flex items-center gap-4 font-mono text-[11px]">
              <span>
                {status.currentIteration.toLocaleString()} /{" "}
                {status.totalIterations.toLocaleString()} ({status.progress}%)
              </span>
              <span>{Math.round(status.elapsedMs)}ms</span>
            </div>
          </div>
        )}

        {/* Visualization Tabs */}
        <div className="flex items-center justify-between border-b border-quanteon-border bg-quanteon-bg px-4 pt-2">
          <div className="flex items-center gap-1 overflow-x-auto">
            {(
              [
                { id: "histogram", label: "Histogram" },
                { id: "density", label: "PDF Density" },
                { id: "cdf", label: "CDF Curve" },
                { id: "convergence", label: "Convergence" },
                { id: "qq", label: "Q-Q Plot" },
                { id: "scatter", label: "Scatter" },
                { id: "boxplot", label: "Box Plot" },
              ] as const
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => setActiveTab(tab.id)}
                className={`px-3 py-2 text-xs font-medium border-b-2 transition-all whitespace-nowrap ${
                  activeTab === tab.id
                    ? "border-quanteon-primary text-quanteon-primary"
                    : "border-transparent text-quanteon-text-secondary hover:text-quanteon-text-primary"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          {/* Output Variable Selector if multiple */}
          {results && results.outputs.length > 1 && (
            <div className="flex items-center gap-2 pb-1 text-xs">
              <span className="text-quanteon-text-secondary">
                Viewing Output:
              </span>
              <select
                value={selectedOutputIndex}
                onChange={(e) =>
                  setSelectedOutputIndex(parseInt(e.target.value))
                }
                className="rounded bg-quanteon-bg-elevated px-2 py-1 text-xs text-quanteon-text-primary border border-quanteon-border"
              >
                {results.outputs.map((out, idx) => (
                  <option key={out.variableId} value={idx}>
                    {out.variableName} ({out.variableSymbol})
                  </option>
                ))}
              </select>
            </div>
          )}
        </div>

        {/* Visualization Content Area */}
        <div className="p-4 flex-1">
          {activeOutput ? (
            <div>
              {activeTab === "histogram" && (
                <HistogramChart
                  data={activeOutput.histogram}
                  statistics={activeOutput.statistics}
                  showDensity={false}
                  showMean={true}
                  showMedian={true}
                  showConfidenceInterval={true}
                  height={380}
                />
              )}

              {activeTab === "density" && (
                <DensityChart
                  series={densitySeries}
                  xLabel={activeOutput.variableName}
                  height={380}
                />
              )}

              {activeTab === "cdf" && (
                <CDFChart
                  data={cdfPoints}
                  empiricalLabel={`${activeOutput.variableSymbol} Empirical CDF`}
                  xLabel={activeOutput.variableName}
                  height={380}
                />
              )}

              {activeTab === "convergence" && (
                <ConvergenceChart
                  data={activeOutput.convergence}
                  variableName={activeOutput.variableName}
                  height={380}
                />
              )}

              {activeTab === "qq" && (
                <QQPlotChart
                  samples={activeOutput.samples}
                  variableName={activeOutput.variableName}
                  height={380}
                />
              )}

              {activeTab === "scatter" && (
                <ScatterPlotChart
                  xSamples={
                    activeVar?.parameters
                      ? activeOutput.samples.map((_, i) => i)
                      : []
                  }
                  ySamples={activeOutput.samples}
                  xName="Sample Sequence / Input Index"
                  yName={activeOutput.variableName}
                  height={380}
                />
              )}

              {activeTab === "boxplot" && (
                <BoxPlotChart
                  series={results.outputs.map((o) => ({
                    id: o.variableId,
                    name: o.variableName,
                    data: o.samples,
                  }))}
                  height={380}
                />
              )}
            </div>
          ) : (
            <div className="flex flex-col items-center justify-center h-80 rounded-xl bg-quanteon-bg-elevated border border-dashed border-quanteon-border p-8 text-center">
              <FlaskConical className="h-12 w-12 text-quanteon-primary/60 mb-3" />
              <h3 className="text-base font-semibold text-quanteon-text-primary mb-1">
                Simulation Awaiting Execution
              </h3>
              <p className="text-xs text-quanteon-text-secondary max-w-md mb-4">
                Configure your stochastic inputs and click{" "}
                <strong>Simulate</strong> to run{" "}
                {config.iterations.toLocaleString()} numerical Monte Carlo
                iterations.
              </p>
              <button
                type="button"
                onClick={runSimulation}
                className="flex items-center gap-2 rounded-xl bg-quanteon-primary px-5 py-2.5 text-xs font-semibold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all shadow-md active:scale-95"
              >
                <Play className="h-4 w-4 fill-current" />
                <span>Simulate Now</span>
              </button>
            </div>
          )}
        </div>
      </main>

      {/* ========================================================================= */}
      {/* RIGHT PANEL: Simulation Settings & Statistical Results */}
      {/* ========================================================================= */}
      <aside className="w-full lg:w-84 border-l border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto">
        <div className="p-4 border-b border-quanteon-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Settings2 className="h-4 w-4 text-quanteon-primary" />
            <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
              Execution & Results
            </h2>
          </div>
          <button
            type="button"
            onClick={() => saveCurrentExperiment()}
            className="text-[11px] text-quanteon-primary hover:underline"
          >
            Save Model
          </button>
        </div>

        {/* Configuration Controls */}
        <div className="p-4 flex flex-col gap-4 border-b border-quanteon-border">
          {/* Iteration Count */}
          <div className="flex flex-col gap-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-semibold text-quanteon-text-primary">
                Iterations (N)
              </span>
              <span className="font-mono text-quanteon-primary font-bold">
                {config.iterations.toLocaleString()}
              </span>
            </div>
            <div className="grid grid-cols-4 gap-1 mt-1">
              {[1000, 10000, 50000, 100000].map((count) => (
                <button
                  key={count}
                  type="button"
                  onClick={() => updateConfig({ iterations: count })}
                  className={`py-1 text-[11px] font-mono rounded border transition-colors ${
                    config.iterations === count
                      ? "bg-quanteon-primary text-quanteon-bg font-bold border-quanteon-primary"
                      : "bg-quanteon-bg border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary"
                  }`}
                >
                  {count >= 1000 ? `${count / 1000}k` : count}
                </button>
              ))}
            </div>
          </div>

          {/* Sampling Method */}
          <div className="flex flex-col gap-1">
            <label className="text-xs font-semibold text-quanteon-text-primary">
              Sampling Strategy
            </label>
            <select
              value={config.samplingMethod}
              onChange={(e) =>
                updateConfig({
                  samplingMethod: e.target.value as SamplingMethod,
                })
              }
              className="rounded bg-quanteon-bg px-2.5 py-1.5 text-xs text-quanteon-text-primary border border-quanteon-border font-medium"
            >
              <option value="monte-carlo">Standard Monte Carlo (IID)</option>
              <option value="stratified">Stratified Sampling</option>
              <option value="latin-hypercube">Latin Hypercube (LHS)</option>
              <option value="antithetic">Antithetic Variates</option>
              <option value="importance">Importance Sampling</option>
            </select>
            <p className="text-[10px] text-quanteon-text-secondary">
              {SAMPLING_METHODS_INFO[config.samplingMethod]?.description}
            </p>
          </div>

          {/* Random Seed */}
          <div className="flex flex-col gap-1">
            <div className="flex items-center justify-between text-xs">
              <span className="font-semibold text-quanteon-text-primary">
                Random Seed
              </span>
              <button
                type="button"
                onClick={() =>
                  updateConfig({ seed: Math.floor(Math.random() * 1000000) })
                }
                className="text-[10px] text-quanteon-primary hover:underline"
              >
                Randomize
              </button>
            </div>
            <input
              type="number"
              value={config.seed ?? ""}
              onChange={(e) =>
                updateConfig({
                  seed: e.target.value ? parseInt(e.target.value) : null,
                })
              }
              placeholder="e.g. 42 (blank for random)"
              className="rounded bg-quanteon-bg px-2.5 py-1.5 text-xs font-mono text-quanteon-text-primary border border-quanteon-border"
            />
          </div>

          {/* Confidence Level */}
          <div className="flex flex-col gap-1">
            <label className="text-xs font-semibold text-quanteon-text-primary">
              Confidence Level
            </label>
            <div className="grid grid-cols-3 gap-1">
              {[0.9, 0.95, 0.99].map((lvl) => (
                <button
                  key={lvl}
                  type="button"
                  onClick={() => updateConfig({ confidenceLevel: lvl })}
                  className={`py-1 text-xs font-mono rounded border transition-colors ${
                    config.confidenceLevel === lvl
                      ? "bg-quanteon-primary text-quanteon-bg font-bold border-quanteon-primary"
                      : "bg-quanteon-bg border-quanteon-border text-quanteon-text-secondary hover:text-quanteon-text-primary"
                  }`}
                >
                  {(lvl * 100).toFixed(0)}%
                </button>
              ))}
            </div>
          </div>

          {/* Action Button */}
          <div className="flex items-center gap-2 pt-2">
            {!isRunning && !isPaused ? (
              <button
                type="button"
                onClick={runSimulation}
                className="flex-1 flex items-center justify-center gap-2 rounded-xl bg-quanteon-primary py-2.5 text-xs font-bold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all shadow-md active:scale-95"
              >
                <Play className="h-3.5 w-3.5 fill-current" />
                <span>Simulate</span>
              </button>
            ) : isPaused ? (
              <button
                type="button"
                onClick={resumeSimulation}
                className="flex-1 flex items-center justify-center gap-2 rounded-xl bg-quanteon-primary py-2.5 text-xs font-bold text-quanteon-bg hover:bg-quanteon-primary/90 transition-all"
              >
                <Play className="h-3.5 w-3.5 fill-current" />
                <span>Resume</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={pauseSimulation}
                className="flex-1 flex items-center justify-center gap-2 rounded-xl bg-quanteon-warning/20 text-quanteon-warning border border-quanteon-warning/40 py-2.5 text-xs font-bold hover:bg-quanteon-warning/30 transition-all"
              >
                <Pause className="h-3.5 w-3.5" />
                <span>Pause</span>
              </button>
            )}

            {(isRunning || isPaused) && (
              <button
                type="button"
                onClick={cancelSimulation}
                className="p-2.5 rounded-xl bg-quanteon-error/20 text-quanteon-error border border-quanteon-error/40 hover:bg-quanteon-error/30"
              >
                <Square className="h-3.5 w-3.5 fill-current" />
              </button>
            )}

            <button
              type="button"
              onClick={resetSimulation}
              title="Reset"
              className="p-2.5 rounded-xl bg-quanteon-bg-elevated text-quanteon-text-secondary border border-quanteon-border hover:text-quanteon-text-primary"
            >
              <RotateCcw className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* Quick Actions */}
        <div className="p-4 border-b border-quanteon-border">
          <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider mb-3">
            Quick Actions
          </h3>
          <div className="flex flex-wrap gap-2">
            <QuickActionCard
              icon={Play}
              title="Run Simulation"
              description="Execute Monte Carlo"
              color="primary"
              size="sm"
              onClick={runSimulation}
              disabled={isRunning || isPaused}
            />
            <QuickActionCard
              icon={Save}
              title="Save Model"
              description="Store experiment"
              color="secondary"
              size="sm"
              onClick={() => saveCurrentExperiment()}
            />
            <QuickActionCard
              icon={Copy}
              title="Duplicate"
              description="Copy model config"
              color="highlight"
              size="sm"
              onClick={() => {
                // Duplicate logic would go here
                console.log("Duplicate model");
              }}
            />
            <QuickActionCard
              icon={Download}
              title="Export Config"
              description="Download JSON"
              color="warning"
              size="sm"
              onClick={() => {
                const configJson = JSON.stringify(
                  {
                    model: model.name,
                    variables: model.variables,
                    expressions: model.expressions,
                    parameters: model.parameters,
                    config,
                  },
                  null,
                  2,
                );
                const blob = new Blob([configJson], {
                  type: "application/json",
                });
                const url = URL.createObjectURL(blob);
                const a = document.createElement("a");
                a.href = url;
                a.download = `${model.name}-config.json`;
                a.click();
                URL.revokeObjectURL(url);
              }}
            />
          </div>
        </div>

        {/* Statistical Results Table */}
        <div className="p-4 flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
              Statistical Summary
            </h3>
            {activeOutput && (
              <span className="text-[10px] font-mono text-quanteon-secondary">
                N = {activeOutput.statistics.count.toLocaleString()}
              </span>
            )}
          </div>

          {activeOutput ? (
            <div className="flex flex-col gap-1.5 text-xs">
              <div className="grid grid-cols-2 gap-1.5">
                <div className="bg-quanteon-bg p-2 rounded border border-quanteon-border flex flex-col">
                  <span className="text-[10px] text-quanteon-text-secondary">
                    Mean (μ)
                  </span>
                  <span className="font-mono text-quanteon-primary font-bold text-sm">
                    {activeOutput.statistics.mean.toFixed(4)}
                  </span>
                </div>
                <div className="bg-quanteon-bg p-2 rounded border border-quanteon-border flex flex-col">
                  <span className="text-[10px] text-quanteon-text-secondary">
                    Median (Q2)
                  </span>
                  <span className="font-mono text-quanteon-secondary font-bold text-sm">
                    {activeOutput.statistics.median.toFixed(4)}
                  </span>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-1.5">
                <div className="bg-quanteon-bg p-2 rounded border border-quanteon-border flex flex-col">
                  <span className="text-[10px] text-quanteon-text-secondary">
                    Std Dev (σ)
                  </span>
                  <span className="font-mono text-quanteon-text-primary font-bold text-sm">
                    {activeOutput.statistics.standardDeviation.toFixed(4)}
                  </span>
                </div>
                <div className="bg-quanteon-bg p-2 rounded border border-quanteon-border flex flex-col">
                  <span className="text-[10px] text-quanteon-text-secondary">
                    Std Error (SE)
                  </span>
                  <span className="font-mono text-quanteon-text-primary font-bold text-sm">
                    {activeOutput.statistics.standardError.toFixed(5)}
                  </span>
                </div>
              </div>

              {/* Detail Rows */}
              <div className="divide-y divide-quanteon-border/60 bg-quanteon-bg rounded-lg border border-quanteon-border p-2 font-mono text-[11px] flex flex-col gap-1">
                <div className="flex justify-between py-1">
                  <span className="text-quanteon-text-secondary">
                    Variance (σ²):
                  </span>
                  <span>{activeOutput.statistics.variance.toFixed(4)}</span>
                </div>
                <div className="flex justify-between py-1">
                  <span className="text-quanteon-text-secondary">
                    Min / Max:
                  </span>
                  <span>
                    [{activeOutput.statistics.min.toFixed(2)},{" "}
                    {activeOutput.statistics.max.toFixed(2)}]
                  </span>
                </div>
                <div className="flex justify-between py-1">
                  <span className="text-quanteon-text-secondary">
                    Q1 / Q3 (IQR):
                  </span>
                  <span>
                    {activeOutput.statistics.q1.toFixed(2)} /{" "}
                    {activeOutput.statistics.q3.toFixed(2)} (
                    {activeOutput.statistics.iqr.toFixed(2)})
                  </span>
                </div>
                <div className="flex justify-between py-1">
                  <span className="text-quanteon-text-secondary">
                    Skewness:
                  </span>
                  <span>{activeOutput.statistics.skewness.toFixed(3)}</span>
                </div>
                <div className="flex justify-between py-1">
                  <span className="text-quanteon-text-secondary">
                    Excess Kurtosis:
                  </span>
                  <span>{activeOutput.statistics.kurtosis.toFixed(3)}</span>
                </div>
                <div className="flex justify-between py-1 text-quanteon-highlight font-semibold">
                  <span>95% Conf Interval:</span>
                  <span>
                    [
                    {activeOutput.statistics.confidenceInterval.lower.toFixed(
                      3,
                    )}
                    ,{" "}
                    {activeOutput.statistics.confidenceInterval.upper.toFixed(
                      3,
                    )}
                    ]
                  </span>
                </div>
              </div>
            </div>
          ) : (
            <div className="text-xs text-quanteon-text-secondary italic text-center py-6">
              No simulation results yet.
            </div>
          )}
        </div>
      </aside>
    </div>
  );
};
