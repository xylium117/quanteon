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
  Cpu,
} from "lucide-react";
import {
  ALL_DISTRIBUTIONS,
  EXAMPLE_EXPERIMENTS,
  SAMPLING_METHODS_INFO,
  type DistributionType,
  type SamplingMethod,
} from "@quanteon/core";
import { checkWebGPUSupport, getGPUExecutor } from "@quanteon/gpu";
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
  const [gpuEnabled, setGpuEnabled] = useState(() => checkWebGPUSupport().supported);
  const [gpuLatencyMs, setGpuLatencyMs] = useState<number | null>(null);

  const handleRunAccelerated = async () => {
    if (gpuEnabled) {
      const t0 = performance.now();
      const gpu = getGPUExecutor({ preferGPU: true });
      await gpu.initialize();
      await gpu.generateRNG(Math.min(config.iterations, 65536), config.seed ?? 42);
      setGpuLatencyMs(performance.now() - t0);
    } else {
      setGpuLatencyMs(null);
    }
    await runSimulation();
  };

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
            Configure stochastic models, Quasi-MC sampling strategies, and inspect full convergence diagnostics.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <NeonButton
            variant={gpuEnabled ? "secondary" : "ghost"}
            size="sm"
            onClick={() => setGpuEnabled((g) => !g)}
            title="Toggle WebGPU parallel RNG acceleration"
          >
            <Cpu className="h-3.5 w-3.5 text-[var(--q-primary)]" />
            <span>{gpuEnabled ? "GPU: ON" : "GPU: OFF"}</span>
          </NeonButton>
          <NeonButton variant="secondary" onClick={() => setVarsModalOpen(true)}>
            <Sliders className="h-3.5 w-3.5" />
            Variables & Expressions ({model.variables.length})
          </NeonButton>
          <NeonButton variant="secondary" onClick={handleSave}>
            <Save className="h-3.5 w-3.5" />
            {savedToast ? "Saved!" : "Save"}
          </NeonButton>
          <NeonButton onClick={handleRunAccelerated} disabled={status.state === "running"}>
            <Play className="h-3.5 w-3.5 fill-current" />
            {status.state === "running" ? `${Math.round(status.progress)}%` : "Simulate"}
          </NeonButton>
          {results && (
            <NeonButton variant="ghost" size="sm" onClick={resetSimulation} title="Reset">
              <RotateCcw className="h-3.5 w-3.5" />
            </NeonButton>
          )}
        </div>
      </div>

      {/* Model & Sampling Config Strip */}
      <GlassCard title="Engine Configuration & Preset Models" icon={Sparkles} className="overflow-visible">
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 items-end">
          <GlassSelect
            label="Preset Model"
            value={model.id}
            options={EXAMPLE_EXPERIMENTS.map((p) => ({
              value: p.id,
              label: p.name,
              description: `${p.variables.length} vars · ${p.expressions.length} exprs`,
            }))}
            onChange={(id) => {
              const preset = EXAMPLE_EXPERIMENTS.find((p) => p.id === id);
              if (preset) loadExperiment(preset);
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
              sublabel={
                gpuLatencyMs !== null
                  ? `GPU RNG: ${gpuLatencyMs.toFixed(1)}ms · ${results!.iterationsCompleted.toLocaleString()} paths`
                  : `${results!.iterationsCompleted.toLocaleString()} paths (${config.samplingMethod})`
              }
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

      {/* Floating Glass Modal: Variables & Expressions */}
      <FloatingModal
        open={varsModalOpen}
        onClose={() => setVarsModalOpen(false)}
        title="Variables & Expressions Editor"
        subtitle="Edit stochastic input distributions and derived mathematical expressions"
        maxWidth="max-w-3xl"
        footer={
          <>
            <NeonButton variant="secondary" size="sm" onClick={handleAddVar}>
              <Plus className="h-3.5 w-3.5" />
              Add Variable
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
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-2.5">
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
                    onChange={(dist) =>
                      updateModel((m) => ({
                        ...m,
                        variables: m.variables.map((x) =>
                          x.id === v.id
                            ? { ...x, distribution: dist as DistributionType }
                            : x,
                        ),
                      }))
                    }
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

          {model.expressions.length > 0 && (
            <div className="border-t border-[var(--q-border)] pt-3">
              <div className="mb-2 text-xs font-semibold text-[var(--q-text-muted)]">
                Model Expressions
              </div>
              <div className="flex flex-col gap-2">
                {model.expressions.map((expr) => (
                  <div
                    key={expr.id}
                    className="flex flex-wrap items-center gap-2 rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-2.5"
                  >
                    <span className="font-mono text-xs font-bold text-[var(--q-primary)] min-w-[70px]">
                      {expr.symbol} =
                    </span>
                    <input
                      value={expr.formula}
                      onChange={(e) =>
                        updateModel((m) => ({
                          ...m,
                          expressions: m.expressions.map((ex) =>
                            ex.id === expr.id ? { ...ex, formula: e.target.value } : ex,
                          ),
                        }))
                      }
                      className="q-input flex-1 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                    />
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </FloatingModal>
    </div>
  );
};
