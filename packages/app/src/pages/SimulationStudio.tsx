import React, { useMemo, useState } from "react";
import {
  ResponsiveContainer,
  ComposedChart,
  Bar,
  Line,
  AreaChart,
  Area,
  LineChart,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from "recharts";
import {
  Play,
  Sliders,
  Plus,
  Trash2,
  Save,
  RotateCcw,
  BarChart3,
  TrendingUp,
  Sigma,
  Sparkles,
  FilePlus2,
  AlertTriangle,
  CheckCircle2,
} from "lucide-react";
import {
  ALL_DISTRIBUTIONS,
  EXAMPLE_EXPERIMENTS,
  SAMPLING_METHODS_INFO,
  getDistribution,
  type DistributionType,
  type ExperimentModel,
  type SamplingMethod,
} from "@quanteon/core";
import { useSimulation } from "@quanteon/ui";
import {
  GlassCard,
  StatTile,
  NeonButton,
  FloatingModal,
  RangeControl,
  GlassSelect,
  PillTabs,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";
import { useSmoothProgress } from "../components/useSmoothProgress";
import {
  LatexExpressionBuilder,
  LatexRender,
  formulaToLatex,
} from "../components/LatexFormulaBuilder";

type StudioChartTab = "histogram" | "cdf" | "convergence" | "percentiles";

export const SimulationStudioPage: React.FC = () => {
  const {
    model,
    updateModel,
    config,
    updateConfig,
    status,
    results,
    runSimulation,
    resetSimulation,
    saveCurrentExperiment,
    loadExperiment,
  } = useSimulation();

  const [chartTab, setChartTab] = useState<StudioChartTab>("histogram");
  const [selectedOutIdx, setSelectedOutIdx] = useState(0);
  const [varsModalOpen, setVarsModalOpen] = useState(false);
  const [savedToast, setSavedToast] = useState(false);

  const { roundedProgress } = useSmoothProgress(status);

  const activeOutput = results?.outputs[selectedOutIdx] ?? results?.outputs[0];

  const histData = useMemo(() => {
    if (!activeOutput) return [];
    const { bins, counts, density } = activeOutput.histogram;
    return bins.map((b, i) => ({
      x: Number(b.toFixed(2)),
      count: counts[i] ?? 0,
      density: Number((density[i] ?? 0).toFixed(4)),
    }));
  }, [activeOutput]);

  const cdfData = useMemo(() => {
    if (!activeOutput) return [];
    const { bins, counts } = activeOutput.histogram;
    const total = counts.reduce((a, b) => a + b, 0) || 1;
    let cum = 0;
    return bins.map((b, i) => {
      cum += counts[i] ?? 0;
      return {
        x: Number(b.toFixed(2)),
        cdf: Number(((cum / total) * 100).toFixed(2)),
      };
    });
  }, [activeOutput]);

  const convData = useMemo(() => {
    if (!activeOutput?.convergence) return [];
    const { iteration, runningMean, confidenceLower, confidenceUpper } =
      activeOutput.convergence;
    return iteration.map((iter, i) => ({
      iter,
      mean: Number((runningMean[i] ?? 0).toFixed(4)),
      lower: Number((confidenceLower[i] ?? 0).toFixed(4)),
      upper: Number((confidenceUpper[i] ?? 0).toFixed(4)),
    }));
  }, [activeOutput]);

  const percentileData = useMemo(() => {
    if (!activeOutput) return [];
    const s = activeOutput.statistics;
    return [
      { label: "Min", value: s.min },
      { label: "P5", value: s.percentiles[5] ?? s.min },
      { label: "P10", value: s.percentiles[10] ?? s.min },
      { label: "Q1 (P25)", value: s.q1 },
      { label: "Median", value: s.median },
      { label: "Q3 (P75)", value: s.q3 },
      { label: "P90", value: s.percentiles[90] ?? s.max },
      { label: "P95", value: s.percentiles[95] ?? s.max },
      { label: "Max", value: s.max },
    ].map((d) => ({ ...d, value: Number(d.value.toFixed(3)) }));
  }, [activeOutput]);

  const extractDeps = (formula: string, known: string[]): string[] => {
    const tokens = new Set(formula.match(/\b[a-zA-Z_][a-zA-Z0-9_]*\b/g) ?? []);
    return known.filter((sym) => sym && tokens.has(sym));
  };

  const handleCreateCustomModel = () => {
    const now = Date.now();
    const exprId = `expr-${now}`;
    const customModel: ExperimentModel = {
      id: `custom-${now}`,
      name: "Custom Stochastic Model",
      description: "User-defined variables, parameters, and mathematical expressions",
      version: 1,
      variables: [
        {
          id: `var-x-${now}`,
          name: "Input X",
          symbol: "x",
          distribution: "normal",
          parameters: { mean: 10, stdDev: 2 },
          description: "Primary stochastic input",
        },
        {
          id: `var-y-${now}`,
          name: "Input Y",
          symbol: "y",
          distribution: "uniform",
          parameters: { min: 0, max: 5 },
          description: "Secondary stochastic input",
        },
      ],
      parameters: [
        {
          id: `param-k-${now}`,
          name: "Scale Factor",
          symbol: "k",
          value: 1.5,
          description: "Deterministic multiplier",
        },
      ],
      expressions: [
        {
          id: exprId,
          name: "Combined Output",
          symbol: "z",
          formula: "k * (x + y)",
          dependencies: ["k", "x", "y"],
          description: "Derived model output",
        },
      ],
      outputVariables: [
        {
          id: `out-${now}`,
          name: "Combined Output",
          symbol: "z",
          expressionId: exprId,
          description: "Tracked output variable",
        },
      ],
      createdAt: now,
      updatedAt: now,
    };
    loadExperiment(customModel);
    setSelectedOutIdx(0);
    setVarsModalOpen(true);
  };

  const handleAddVar = () => {
    const idx = model.variables.length + 1;
    updateModel((m) => ({
      ...m,
      variables: [
        ...m.variables,
        {
          id: `var-${Date.now()}`,
          name: `Variable ${idx}`,
          symbol: `x${idx}`,
          distribution: "normal",
          parameters: { mean: 0, stdDev: 1 },
          description: "Stochastic input",
        },
      ],
    }));
  };

  const handleAddParam = () => {
    const idx = model.parameters.length + 1;
    updateModel((m) => ({
      ...m,
      parameters: [
        ...m.parameters,
        {
          id: `param-${Date.now()}`,
          name: `Parameter ${idx}`,
          symbol: `c${idx}`,
          value: 1,
          description: "Fixed constant",
        },
      ],
    }));
  };

  const handleAddExpr = () => {
    const idx = model.expressions.length + 1;
    const id = `expr-${Date.now()}`;
    const symbol = `y${idx}`;
    const name = `Expression ${idx}`;
    const firstSym = model.variables[0]?.symbol ?? "1";
    const known = [
      ...model.variables.map((v) => v.symbol),
      ...model.parameters.map((p) => p.symbol),
      ...model.expressions.map((e) => e.symbol),
    ];
    updateModel((m) => ({
      ...m,
      expressions: [
        ...m.expressions,
        {
          id,
          name,
          symbol,
          formula: firstSym,
          dependencies: extractDeps(firstSym, known),
          description: "Derived formula",
        },
      ],
      outputVariables: [
        ...m.outputVariables,
        {
          id: `out-${Date.now()}`,
          name,
          symbol,
          expressionId: id,
          description: "Tracked output",
        },
      ],
    }));
  };

  const toggleOutputExpr = (exprId: string) => {
    updateModel((m) => {
      const exists = m.outputVariables.some((o) => o.expressionId === exprId);
      if (exists) {
        const next = m.outputVariables.filter((o) => o.expressionId !== exprId);
        return {
          ...m,
          outputVariables: next.length > 0 ? next : m.outputVariables,
        };
      }
      const expr = m.expressions.find((e) => e.id === exprId);
      if (!expr) return m;
      return {
        ...m,
        outputVariables: [
          ...m.outputVariables,
          {
            id: `out-${expr.id}`,
            name: expr.name,
            symbol: expr.symbol,
            expressionId: expr.id,
            description: expr.description ?? "Tracked output",
          },
        ],
      };
    });
  };

  const presetOptions = useMemo(() => {
    const isPreset = EXAMPLE_EXPERIMENTS.some((p) => p.id === model.id);
    const list = EXAMPLE_EXPERIMENTS.map((p) => ({
      value: p.id,
      label: p.name,
      description: `${p.variables.length} vars · ${p.expressions.length} exprs`,
    }));
    if (!isPreset) {
      list.unshift({
        value: model.id,
        label: `${model.name} (Custom)`,
        description: `${model.variables.length} vars · ${model.expressions.length} exprs`,
      });
    }
    return list;
  }, [model.id, model.name, model.variables.length, model.expressions.length]);

  const handleSave = () => {
    saveCurrentExperiment();
    setSavedToast(true);
    setTimeout(() => setSavedToast(false), 2000);
  };

  return (
    <div className="flex flex-col gap-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Monte Carlo Simulation Studio
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Build custom stochastic models with LaTeX equations, Quasi-MC sampling, and full convergence diagnostics.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <NeonButton variant="secondary" size="sm" onClick={handleCreateCustomModel}>
            <FilePlus2 className="h-3.5 w-3.5" />
            New Model
          </NeonButton>
          <NeonButton variant="secondary" onClick={() => setVarsModalOpen(true)}>
            <Sliders className="h-3.5 w-3.5" />
            Model & Equations ({model.variables.length})
          </NeonButton>
          <NeonButton variant="secondary" onClick={handleSave}>
            <Save className="h-3.5 w-3.5" />
            {savedToast ? "Saved!" : "Save"}
          </NeonButton>
          <NeonButton onClick={runSimulation} disabled={status.state === "running"}>
            <Play className="h-3.5 w-3.5 fill-current" />
            {status.state === "running" ? `${roundedProgress}%` : "Simulate"}
          </NeonButton>
          {results && (
            <NeonButton variant="ghost" size="sm" onClick={resetSimulation} title="Reset">
              <RotateCcw className="h-3.5 w-3.5" />
            </NeonButton>
          )}
        </div>
      </div>

      {/* Model & Sampling Config Strip */}
      <GlassCard title="Engine Configuration & Models" icon={Sparkles} className="overflow-visible">
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 items-end">
          <GlassSelect
            label="Active Model"
            value={model.id}
            options={presetOptions}
            onChange={(id) => {
              const preset = EXAMPLE_EXPERIMENTS.find((p) => p.id === id);
              if (preset) {
                loadExperiment(preset);
                setSelectedOutIdx(0);
              }
            }}
          />

          <GlassSelect
            label="Sampling Strategy"
            value={config.samplingMethod}
            options={Object.entries(SAMPLING_METHODS_INFO).map(([key, info]) => ({
              value: key,
              label: info.name,
            }))}
            onChange={(val) =>
              updateConfig({ samplingMethod: val as SamplingMethod })
            }
          />

          <RangeControl
            label="Iterations (N)"
            value={config.iterations}
            min={1000}
            max={50000}
            step={1000}
            format={(v) => v.toLocaleString()}
            onChange={(v) => updateConfig({ iterations: v })}
          />

          <div className="flex flex-col gap-1.5">
            <label className="text-xs font-medium text-[var(--q-text-muted)]">
              PRNG Seed
            </label>
            <input
              type="number"
              value={config.seed ?? 42}
              onChange={(e) => updateConfig({ seed: Number(e.target.value) || 42 })}
              className="q-input rounded-xl px-3 py-2 text-xs font-mono"
            />
          </div>
        </div>
      </GlassCard>

      {/* Error Alert Banner */}
      {status.state === "error" && status.error && (
        <div className="flex items-start gap-3 rounded-2xl border border-[color-mix(in_srgb,var(--q-danger)_55%,transparent)] bg-[color-mix(in_srgb,var(--q-danger)_12%,transparent)] px-4 py-3 text-xs text-[var(--q-text)]">
          <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--q-danger)] mt-0.5" />
          <div className="min-w-0 flex-1">
            <div className="font-semibold text-[var(--q-danger)]">Simulation Error</div>
            <div className="mt-0.5 font-mono text-[11px] text-[var(--q-text-muted)] break-words">
              {status.error}
            </div>
          </div>
          <NeonButton variant="secondary" size="sm" onClick={() => setVarsModalOpen(true)}>
            Fix Formula
          </NeonButton>
        </div>
      )}

      {/* Active Model Mathematical Specification (Live LaTeX) */}
      <GlassCard
        title={`Model Specification: ${model.name}`}
        subtitle={model.description}
        icon={Sigma}
        action={
          <NeonButton variant="ghost" size="sm" onClick={() => setVarsModalOpen(true)}>
            <Sliders className="h-3.5 w-3.5" />
            Edit LaTeX Equations
          </NeonButton>
        }
      >
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap gap-2">
            {model.variables.map((v) => {
              const pStr = Object.entries(v.parameters)
                .map(([k, val]) => `${k}=${val}`)
                .join(",\\ ");
              return (
                <div
                  key={v.id}
                  className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-1.5 text-xs"
                >
                  <LatexRender
                    latex={`${formulaToLatex(v.symbol)} \\sim \\text{${v.distribution}}(${pStr})`}
                  />
                </div>
              );
            })}
            {model.parameters.map((p) => (
              <div
                key={p.id}
                className="rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-1.5 text-xs"
              >
                <LatexRender latex={`${formulaToLatex(p.symbol)} = ${p.value}`} />
              </div>
            ))}
          </div>
          {model.expressions.length > 0 && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
              {model.expressions.map((expr) => {
                const isOutput = model.outputVariables.some(
                  (o) => o.expressionId === expr.id,
                );
                return (
                  <div
                    key={expr.id}
                    className="flex items-center justify-between gap-2 rounded-xl border border-[var(--q-border)] bg-[color-mix(in_srgb,var(--q-primary)_5%,var(--q-bg-input))] px-3.5 py-2 overflow-x-auto"
                  >
                    <LatexRender
                      latex={`${formulaToLatex(expr.symbol)} = ${formulaToLatex(expr.formula)}`}
                      className="text-xs sm:text-sm text-[var(--q-text)]"
                    />
                    {isOutput && (
                      <span className="shrink-0 rounded-full border border-[color-mix(in_srgb,var(--q-secondary)_45%,transparent)] bg-[color-mix(in_srgb,var(--q-secondary)_14%,transparent)] px-2 py-0.5 text-[10px] font-semibold text-[var(--q-secondary)]">
                        Output
                      </span>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </GlassCard>

      {/* Output KPIs */}
      {activeOutput ? (
        <>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
            <StatTile
              label="Sample Mean"
              value={activeOutput.statistics.mean.toFixed(4)}
              sublabel={`Median: ${activeOutput.statistics.median.toFixed(4)}`}
              icon={Sigma}
              accent="primary"
            />
            <StatTile
              label="Std Deviation"
              value={activeOutput.statistics.standardDeviation.toFixed(4)}
              sublabel={`Skew: ${activeOutput.statistics.skewness.toFixed(2)} · Kurt: ${activeOutput.statistics.kurtosis.toFixed(2)}`}
              icon={BarChart3}
              accent="accent"
            />
            <StatTile
              label="95% Interval (P5 – P95)"
              value={`${(activeOutput.statistics.percentiles[5] ?? activeOutput.statistics.min).toFixed(2)} .. ${(activeOutput.statistics.percentiles[95] ?? activeOutput.statistics.max).toFixed(2)}`}
              sublabel={`IQR: ${(activeOutput.statistics.q3 - activeOutput.statistics.q1).toFixed(3)}`}
              icon={TrendingUp}
              accent="secondary"
            />
            <StatTile
              label="Execution Speed"
              value={`${results!.executionTimeMs.toFixed(0)} ms`}
              sublabel={`${results!.iterationsCompleted.toLocaleString()} paths (${config.samplingMethod})`}
              icon={Sparkles}
              accent="warning"
            />
          </div>

          {/* Visualization Tabs */}
          <GlassCard
            title={`Output Analytics: ${activeOutput.variableName}`}
            subtitle="Interactive Recharts engine bound directly to SimulationExecutor output"
            icon={BarChart3}
            action={
              <div className="flex flex-wrap items-center gap-2">
                {results!.outputs.length > 1 && (
                  <GlassSelect
                    compact
                    value={String(selectedOutIdx)}
                    options={results!.outputs.map((o, idx) => ({
                      value: String(idx),
                      label: o.variableName,
                    }))}
                    onChange={(v) => setSelectedOutIdx(Number(v))}
                    className="min-w-[150px]"
                  />
                )}
                <PillTabs
                  tabs={[
                    { id: "histogram", label: "Histogram" },
                    { id: "cdf", label: "Empirical CDF" },
                    { id: "convergence", label: "Convergence" },
                    { id: "percentiles", label: "Percentiles" },
                  ]}
                  active={chartTab}
                  onChange={setChartTab}
                />
              </div>
            }
          >
            <ChartFrame height={350}>
              {chartTab === "histogram" && (
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={260}>
                  <ComposedChart data={histData} margin={{ top: 12, right: 20, left: 0, bottom: 10 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <Tooltip content={<GlassTooltip labelPrefix="Bin " />} />
                    <ReferenceLine
                      x={Number(activeOutput.statistics.mean.toFixed(2))}
                      stroke={CHART_COLORS.warning}
                      strokeDasharray="4 4"
                    />
                    <Bar dataKey="count" name="Frequency" fill={CHART_COLORS.primary} fillOpacity={0.75} radius={[4, 4, 0, 0]} />
                  </ComposedChart>
                </ResponsiveContainer>
              )}

              {chartTab === "cdf" && (
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={260}>
                  <AreaChart data={cdfData} margin={{ top: 12, right: 20, left: 0, bottom: 10 }}>
                    <defs>
                      <linearGradient id="studioCdfGrad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor="var(--q-secondary)" stopOpacity={0.4} />
                        <stop offset="95%" stopColor="var(--q-secondary)" stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                    <Tooltip content={<GlassTooltip labelPrefix="x = " valueFormatter={(v) => `${v}%`} />} />
                    <Area
                      type="monotone"
                      dataKey="cdf"
                      name="P(X ≤ x)"
                      stroke={CHART_COLORS.secondary}
                      strokeWidth={2.4}
                      fill="url(#studioCdfGrad)"
                    />
                  </AreaChart>
                </ResponsiveContainer>
              )}

              {chartTab === "convergence" && (
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={260}>
                  <LineChart data={convData} margin={{ top: 12, right: 20, left: 0, bottom: 10 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="iter" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} domain={["auto", "auto"]} />
                    <Tooltip content={<GlassTooltip labelPrefix="N = " />} />
                    <Line type="monotone" dataKey="upper" name="CI Upper" stroke={CHART_COLORS.accent} strokeDasharray="4 4" dot={false} />
                    <Line type="monotone" dataKey="mean" name="Running Mean" stroke={CHART_COLORS.primary} strokeWidth={2.4} dot={false} />
                    <Line type="monotone" dataKey="lower" name="CI Lower" stroke={CHART_COLORS.accent} strokeDasharray="4 4" dot={false} />
                  </LineChart>
                </ResponsiveContainer>
              )}

              {chartTab === "percentiles" && (
                <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={260}>
                  <ComposedChart data={percentileData} margin={{ top: 12, right: 20, left: 0, bottom: 10 }}>
                    <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                    <XAxis dataKey="label" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                    <Tooltip content={<GlassTooltip />} />
                    <Bar dataKey="value" name="Quantile Value" fill={CHART_COLORS.accent} radius={[6, 6, 0, 0]} />
                  </ComposedChart>
                </ResponsiveContainer>
              )}
            </ChartFrame>
          </GlassCard>
        </>
      ) : (
        <GlassCard title="Ready to Simulate" subtitle="Click 'Simulate' above to execute the active stochastic model" icon={Play}>
          <div className="flex flex-col items-center justify-center py-12 text-center">
            <p className="text-sm text-[var(--q-text-muted)] max-w-md">
              Model <strong className="text-[var(--q-text)]">{model.name}</strong> has{" "}
              {model.variables.length} stochastic variables and {model.expressions.length} expressions ready for Monte Carlo evaluation.
            </p>
            <NeonButton className="mt-4" onClick={runSimulation}>
              <Play className="h-4 w-4 fill-current" />
              Run {config.iterations.toLocaleString()} Iterations
            </NeonButton>
          </div>
        </GlassCard>
      )}

      {/* Floating Glass Modal: Model, Variables & LaTeX Expression Builder */}
      <FloatingModal
        open={varsModalOpen}
        onClose={() => setVarsModalOpen(false)}
        title="Model, Variables & LaTeX Expression Builder"
        subtitle="Create or customize your stochastic model, distributions, constants, and LaTeX equations"
        maxWidth="max-w-4xl"
        footer={
          <>
            <NeonButton variant="secondary" size="sm" onClick={handleAddVar}>
              <Plus className="h-3.5 w-3.5" />
              Add Variable
            </NeonButton>
            <NeonButton variant="secondary" size="sm" onClick={handleAddParam}>
              <Plus className="h-3.5 w-3.5" />
              Add Constant
            </NeonButton>
            <NeonButton variant="secondary" size="sm" onClick={handleAddExpr}>
              <Plus className="h-3.5 w-3.5" />
              Add Expression
            </NeonButton>
            <NeonButton
              size="sm"
              onClick={() => {
                setVarsModalOpen(false);
                runSimulation();
              }}
            >
              Apply & Simulate
            </NeonButton>
          </>
        }
      >
        <div className="flex flex-col gap-5">
          {/* Model Identity */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label className="text-[11px] font-semibold text-[var(--q-text-muted)]">
                Model Name
              </label>
              <input
                value={model.name}
                onChange={(e) =>
                  updateModel((m) => ({ ...m, name: e.target.value, updatedAt: Date.now() }))
                }
                className="q-input rounded-xl px-3 py-2 text-xs font-medium"
                placeholder="My Custom Experiment"
              />
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-[11px] font-semibold text-[var(--q-text-muted)]">
                Description
              </label>
              <input
                value={model.description}
                onChange={(e) =>
                  updateModel((m) => ({
                    ...m,
                    description: e.target.value,
                    updatedAt: Date.now(),
                  }))
                }
                className="q-input rounded-xl px-3 py-2 text-xs"
                placeholder="Short summary of what this model simulates"
              />
            </div>
          </div>

          {/* Stochastic Variables */}
          <div className="flex flex-col gap-2.5">
            <div className="text-xs font-semibold text-[var(--q-text-muted)]">
              Stochastic Variables ({model.variables.length})
            </div>
            {model.variables.map((v) => (
              <div
                key={v.id}
                className="grid grid-cols-1 sm:grid-cols-12 gap-2.5 items-center rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-3"
              >
                <input
                  value={v.name}
                  onChange={(e) =>
                    updateModel((m) => ({
                      ...m,
                      variables: m.variables.map((x) =>
                        x.id === v.id ? { ...x, name: e.target.value } : x,
                      ),
                    }))
                  }
                  className="q-input sm:col-span-3 rounded-lg px-2.5 py-1.5 text-xs"
                  placeholder="Name"
                />
                <input
                  value={v.symbol}
                  onChange={(e) =>
                    updateModel((m) => ({
                      ...m,
                      variables: m.variables.map((x) =>
                        x.id === v.id ? { ...x, symbol: e.target.value } : x,
                      ),
                    }))
                  }
                  className="q-input sm:col-span-2 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                  placeholder="Symbol"
                />
                <div className="sm:col-span-3">
                  <GlassSelect
                    compact
                    value={v.distribution}
                    options={ALL_DISTRIBUTIONS.map((d) => ({
                      value: d.type,
                      label: d.name,
                    }))}
                    onChange={(dist) => {
                      const distType = dist as DistributionType;
                      const def = getDistribution(distType);
                      const nextParams: Record<string, number> = {};
                      for (const p of def.parameters) {
                        if (typeof p.defaultValue === "number") {
                          nextParams[p.name] = p.defaultValue;
                        }
                      }
                      updateModel((m) => ({
                        ...m,
                        variables: m.variables.map((x) =>
                          x.id === v.id
                            ? { ...x, distribution: distType, parameters: nextParams }
                            : x,
                        ),
                      }));
                    }}
                  />
                </div>
                <div className="sm:col-span-3 flex flex-wrap gap-1.5">
                  {Object.entries(v.parameters).map(([pk, pv]) => (
                    <label key={pk} className="flex items-center gap-1 text-[10px] font-mono text-[var(--q-text-muted)]">
                      {pk}:
                      <input
                        type="number"
                        step="0.1"
                        value={pv}
                        onChange={(e) =>
                          updateModel((m) => ({
                            ...m,
                            variables: m.variables.map((x) =>
                              x.id === v.id
                                ? {
                                    ...x,
                                    parameters: {
                                      ...x.parameters,
                                      [pk]: Number(e.target.value),
                                    },
                                  }
                                : x,
                            ),
                          }))
                        }
                        className="q-input w-16 rounded px-1.5 py-0.5 text-[11px] font-mono"
                      />
                    </label>
                  ))}
                </div>
                <div className="sm:col-span-1 flex justify-end">
                  <button
                    type="button"
                    onClick={() =>
                      updateModel((m) => ({
                        ...m,
                        variables: m.variables.filter((x) => x.id !== v.id),
                      }))
                    }
                    className="rounded-lg p-1.5 text-[var(--q-danger)] hover:bg-white/5 cursor-pointer"
                    aria-label="Remove variable"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>

          {/* Deterministic Parameters */}
          {model.parameters.length > 0 && (
            <div className="border-t border-[var(--q-border)] pt-3 flex flex-col gap-2.5">
              <div className="text-xs font-semibold text-[var(--q-text-muted)]">
                Deterministic Constants ({model.parameters.length})
              </div>
              {model.parameters.map((param) => (
                <div
                  key={param.id}
                  className="grid grid-cols-1 sm:grid-cols-12 gap-2.5 items-center rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-2.5"
                >
                  <input
                    value={param.name}
                    onChange={(e) =>
                      updateModel((m) => ({
                        ...m,
                        parameters: m.parameters.map((p) =>
                          p.id === param.id ? { ...p, name: e.target.value } : p,
                        ),
                      }))
                    }
                    className="q-input sm:col-span-5 rounded-lg px-2.5 py-1.5 text-xs"
                    placeholder="Constant Name"
                  />
                  <input
                    value={param.symbol}
                    onChange={(e) =>
                      updateModel((m) => ({
                        ...m,
                        parameters: m.parameters.map((p) =>
                          p.id === param.id ? { ...p, symbol: e.target.value } : p,
                        ),
                      }))
                    }
                    className="q-input sm:col-span-3 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                    placeholder="Symbol"
                  />
                  <input
                    type="number"
                    step="0.1"
                    value={param.value}
                    onChange={(e) =>
                      updateModel((m) => ({
                        ...m,
                        parameters: m.parameters.map((p) =>
                          p.id === param.id ? { ...p, value: Number(e.target.value) } : p,
                        ),
                      }))
                    }
                    className="q-input sm:col-span-3 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                  />
                  <div className="sm:col-span-1 flex justify-end">
                    <button
                      type="button"
                      onClick={() =>
                        updateModel((m) => ({
                          ...m,
                          parameters: m.parameters.filter((p) => p.id !== param.id),
                        }))
                      }
                      className="rounded-lg p-1.5 text-[var(--q-danger)] hover:bg-white/5 cursor-pointer"
                      aria-label="Remove constant"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}

          {/* Expressions with LaTeX Display & Builder */}
          <div className="border-t border-[var(--q-border)] pt-3 flex flex-col gap-3">
            <div className="text-xs font-semibold text-[var(--q-text-muted)]">
              Model Expressions & LaTeX Builder ({model.expressions.length})
            </div>
            {model.expressions.map((expr, exprIdx) => {
              const isOutput = model.outputVariables.some(
                (o) => o.expressionId === expr.id,
              );
              const availableSymbols = [
                ...model.variables.map((v) => v.symbol),
                ...model.parameters.map((p) => p.symbol),
                ...model.expressions.slice(0, exprIdx).map((e) => e.symbol),
              ].filter(Boolean);

              return (
                <div
                  key={expr.id}
                  className="flex flex-col gap-2.5 rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-3"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      value={expr.name}
                      onChange={(e) =>
                        updateModel((m) => ({
                          ...m,
                          expressions: m.expressions.map((ex) =>
                            ex.id === expr.id ? { ...ex, name: e.target.value } : ex,
                          ),
                          outputVariables: m.outputVariables.map((o) =>
                            o.expressionId === expr.id ? { ...o, name: e.target.value } : o,
                          ),
                        }))
                      }
                      className="q-input flex-1 min-w-[140px] rounded-lg px-2.5 py-1.5 text-xs"
                      placeholder="Expression Name"
                    />
                    <div className="flex items-center gap-1.5">
                      <span className="text-[11px] font-mono text-[var(--q-text-dim)]">
                        Symbol:
                      </span>
                      <input
                        value={expr.symbol}
                        onChange={(e) =>
                          updateModel((m) => ({
                            ...m,
                            expressions: m.expressions.map((ex) =>
                              ex.id === expr.id ? { ...ex, symbol: e.target.value } : ex,
                            ),
                            outputVariables: m.outputVariables.map((o) =>
                              o.expressionId === expr.id ? { ...o, symbol: e.target.value } : o,
                            ),
                          }))
                        }
                        className="q-input w-24 rounded-lg px-2.5 py-1.5 text-xs font-mono font-semibold text-[var(--q-primary)]"
                        placeholder="y"
                      />
                    </div>
                    <button
                      type="button"
                      onClick={() => toggleOutputExpr(expr.id)}
                      className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer ${
                        isOutput
                          ? "border-[var(--q-secondary)] bg-[color-mix(in_srgb,var(--q-secondary)_16%,transparent)] text-[var(--q-secondary)]"
                          : "border-[var(--q-border)] text-[var(--q-text-muted)] hover:text-[var(--q-text)]"
                      }`}
                      title="Track this expression as a simulation output"
                    >
                      <CheckCircle2 className="h-3 w-3" />
                      {isOutput ? "Tracked Output" : "Intermediate"}
                    </button>
                    {model.expressions.length > 1 && (
                      <button
                        type="button"
                        onClick={() =>
                          updateModel((m) => {
                            const remaining = m.expressions.filter((ex) => ex.id !== expr.id);
                            const remainingOutputs = m.outputVariables.filter(
                              (o) => o.expressionId !== expr.id,
                            );
                            const fallback = remaining[0];
                            return {
                              ...m,
                              expressions: remaining,
                              outputVariables:
                                remainingOutputs.length > 0
                                  ? remainingOutputs
                                  : fallback
                                    ? [
                                        {
                                          id: `out-${fallback.id}`,
                                          name: fallback.name,
                                          symbol: fallback.symbol,
                                          expressionId: fallback.id,
                                          description: fallback.description ?? "Tracked output",
                                        },
                                      ]
                                    : [],
                            };
                          })
                        }
                        className="rounded-lg p-1.5 text-[var(--q-danger)] hover:bg-white/5 cursor-pointer"
                        aria-label="Remove expression"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>

                  <LatexExpressionBuilder
                    symbol={expr.symbol}
                    formula={expr.formula}
                    availableSymbols={availableSymbols}
                    onChange={(nextFormula) =>
                      updateModel((m) => ({
                        ...m,
                        expressions: m.expressions.map((ex) =>
                          ex.id === expr.id
                            ? {
                                ...ex,
                                formula: nextFormula,
                                dependencies: extractDeps(nextFormula, availableSymbols),
                              }
                            : ex,
                        ),
                      }))
                    }
                  />
                </div>
              );
            })}
          </div>
        </div>
      </FloatingModal>
    </div>
  );
};
