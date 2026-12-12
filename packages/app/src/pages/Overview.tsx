import React, { useMemo } from "react";
import {
  ResponsiveContainer,
  AreaChart,
  Area,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Cell,
} from "recharts";
import {
  FlaskConical,
  Briefcase,
  Activity,
  Database,
  Atom,
  Cpu,
  Play,
  ArrowUpRight,
  Sparkles,
  BarChart3,
  Shield,
  GitCompare,
} from "lucide-react";
import { EXAMPLE_EXPERIMENTS, type ViewMode } from "@quanteon/core";
import { useSimulation } from "../context/SimulationContext";
import {
  GlassCard,
  StatTile,
  NeonButton,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

const ENGINE_LAUNCHPAD: {
  id: ViewMode;
  title: string;
  pkg: string;
  desc: string;
  icon: typeof FlaskConical;
  accent: "primary" | "secondary" | "accent" | "warning" | "danger";
}[] = [
  {
    id: "studio",
    title: "Monte Carlo Studio",
    pkg: "@quanteon/core",
    desc: "Sobol/LHS/Halton simulation engine with floating variables & expression builder",
    icon: FlaskConical,
    accent: "primary",
  },
  {
    id: "portfolio",
    title: "Portfolio & Risk Premia",
    pkg: "@quanteon/core",
    desc: "Multi-factor risk parity, ERC, min-variance, and rolling rebalance backtester",
    icon: Briefcase,
    accent: "secondary",
  },
  {
    id: "backtest",
    title: "Event Backtest & Execution",
    pkg: "@quanteon/backtest",
    desc: "Almgren-Chriss optimal liquidation, L2 OrderBook depth, and strategy replay",
    icon: Activity,
    accent: "accent",
  },
  {
    id: "data",
    title: "Market Data Fabric",
    pkg: "@quanteon/data",
    desc: "GBM, Heston, Merton Jumps, Hawkes ticks, FeatureStore, and 7 providers",
    icon: Database,
    accent: "warning",
  },
  {
    id: "research",
    title: "Advanced Research Lab",
    pkg: "@quanteon/core/advanced",
    desc: "SM-rBergomi rough vol, Path Signatures, FNO/Neural SDE, SQA, Causal DAG",
    icon: Atom,
    accent: "primary",
  },
  {
    id: "compute",
    title: "WebGPU & Compute",
    pkg: "@quanteon/gpu",
    desc: "WGSL compute dispatch planner with automatic CPU fallback benchmarks",
    icon: Cpu,
    accent: "secondary",
  },
];

export const OverviewPage: React.FC = () => {
  const {
    savedExperiments,
    results,
    model,
    status,
    setActiveView,
    runSimulation,
    loadExperiment,
  } = useSimulation();

  const activeOutput = results?.outputs[0];

  const previewHistogram = useMemo(() => {
    if (activeOutput?.histogram?.bins?.length) {
      return activeOutput.histogram.bins.map((bin, idx) => ({
        x: Number(bin.toFixed(2)),
        density: Number((activeOutput.histogram.density[idx] ?? 0).toFixed(4)),
      }));
    }
    // Live bell preview when idle
    return Array.from({ length: 28 }, (_, i) => {
      const x = -3 + (i / 27) * 6;
      return {
        x: Number(x.toFixed(2)),
        density: Number((Math.exp(-0.5 * x * x) / Math.sqrt(2 * Math.PI)).toFixed(4)),
      };
    });
  }, [activeOutput]);

  const distMix = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const exp of savedExperiments) {
      for (const v of exp.model.variables) {
        counts[v.distribution] = (counts[v.distribution] || 0) + 1;
      }
    }
    if (Object.keys(counts).length === 0) {
      return [
        { name: "normal", count: 4 },
        { name: "lognormal", count: 3 },
        { name: "uniform", count: 2 },
        { name: "triangular", count: 2 },
      ];
    }
    return Object.entries(counts).map(([name, count]) => ({ name, count }));
  }, [savedExperiments]);

  return (
    <div className="flex flex-col gap-5">
      {/* Hero Banner */}
      <div className="q-glass relative overflow-hidden rounded-3xl p-5 sm:p-7">
        <div
          className="pointer-events-none absolute -right-16 -top-16 h-56 w-56 rounded-full blur-3xl opacity-25"
          style={{ background: "var(--q-primary)" }}
        />
        <div
          className="pointer-events-none absolute -bottom-20 left-1/3 h-48 w-48 rounded-full blur-3xl opacity-20"
          style={{ background: "var(--q-accent)" }}
        />

        <div className="relative flex flex-col lg:flex-row lg:items-center lg:justify-between gap-5">
          <div className="max-w-2xl">
            <div className="inline-flex items-center gap-2 rounded-full border border-[var(--q-border-strong)] bg-[color-mix(in_srgb,var(--q-primary)_12%,transparent)] px-3 py-1 text-[11px] font-mono font-semibold text-[var(--q-primary)]">
              <Sparkles className="h-3 w-3" />
              QUANTEON · FULL-STACK QUANTITATIVE ENGINE
            </div>
            <h1 className="mt-3 text-2xl sm:text-3xl font-extrabold tracking-tight text-[var(--q-text)]">
              Unified Stochastic, Portfolio, Backtest & Research Command Center
            </h1>
            <p className="mt-2 text-xs sm:text-sm leading-relaxed text-[var(--q-text-muted)]">
              Every module in <code className="text-[var(--q-primary)]">@quanteon/core</code>,{" "}
              <code className="text-[var(--q-secondary)]">@quanteon/backtest</code>,{" "}
              <code className="text-[var(--q-accent)]">@quanteon/data</code>, and{" "}
              <code className="text-[var(--q-warning)]">@quanteon/gpu</code> runs live in this workspace.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2.5 shrink-0">
            <NeonButton onClick={runSimulation} disabled={status.state === "running"}>
              <Play className="h-3.5 w-3.5 fill-current" />
              {status.state === "running" ? `Running (${status.progress}%)` : "Run Active Model"}
            </NeonButton>
            <NeonButton variant="secondary" onClick={() => setActiveView("research")}>
              <Atom className="h-3.5 w-3.5" />
              Open Research Lab
            </NeonButton>
          </div>
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Active Experiment"
          value={model.name}
          sublabel={`${model.variables.length} variables · ${model.outputVariables.length} outputs`}
          icon={FlaskConical}
          accent="primary"
        />
        <StatTile
          label="Last Run Mean"
          value={activeOutput ? activeOutput.statistics.mean.toFixed(3) : "Ready"}
          sublabel={
            results
              ? `${results.iterationsCompleted.toLocaleString()} paths in ${results.executionTimeMs.toFixed(0)}ms`
              : "Click Run Active Model"
          }
          icon={BarChart3}
          accent="secondary"
        />
        <StatTile
          label="Saved Models"
          value={savedExperiments.length || EXAMPLE_EXPERIMENTS.length}
          sublabel="Preserved in workspace history"
          icon={Shield}
          accent="accent"
        />
        <StatTile
          label="Connected Engines"
          value="6 / 6"
          sublabel="Core · Portfolio · Backtest · Data · Research · GPU"
          icon={Cpu}
          accent="warning"
        />
      </div>

      {/* Engine Launchpad Grid */}
      <div>
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-sm font-bold uppercase tracking-wider text-[var(--q-text-muted)]">
            Interactive Backend Workbenches
          </h2>
          <span className="text-xs font-mono text-[var(--q-text-dim)]">
            Press ⌘K to jump anywhere
          </span>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3.5">
          {ENGINE_LAUNCHPAD.map((card) => {
            const Icon = card.icon;
            return (
              <button
                key={card.id}
                type="button"
                onClick={() => setActiveView(card.id)}
                className="q-glass group relative flex flex-col justify-between rounded-2xl p-4 text-left transition-all duration-200 hover:-translate-y-0.5 hover:border-[var(--q-primary)] cursor-pointer"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2.5">
                    <div className="flex h-9 w-9 items-center justify-center rounded-xl border border-[var(--q-border-strong)] bg-[color-mix(in_srgb,var(--q-primary)_12%,transparent)] text-[var(--q-primary)]">
                      <Icon className="h-4 w-4" />
                    </div>
                    <div>
                      <div className="text-sm font-bold text-[var(--q-text)]">
                        {card.title}
                      </div>
                      <div className="font-mono text-[10px] text-[var(--q-primary)]">
                        {card.pkg}
                      </div>
                    </div>
                  </div>
                  <ArrowUpRight className="h-4 w-4 text-[var(--q-text-muted)] transition-transform group-hover:translate-x-0.5 group-hover:-translate-y-0.5 group-hover:text-[var(--q-primary)]" />
                </div>
                <p className="mt-3 text-xs leading-relaxed text-[var(--q-text-muted)]">
                  {card.desc}
                </p>
              </button>
            );
          })}
        </div>
      </div>

      {/* Live Preview Charts */}
      <div className="grid grid-cols-1 xl:grid-cols-3 gap-5">
        <GlassCard
          title={
            activeOutput
              ? `Active Output Distribution: ${activeOutput.variableName}`
              : "Stochastic Output Density Preview"
          }
          subtitle="Real-time Recharts density surface bound to SimulationContext"
          icon={BarChart3}
          accent="primary"
          className="xl:col-span-2"
          action={
            <NeonButton size="sm" variant="secondary" onClick={() => setActiveView("studio")}>
              Open Studio
            </NeonButton>
          }
        >
          <ChartFrame height={280}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <AreaChart data={previewHistogram} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <defs>
                  <linearGradient id="ovDensityGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="var(--q-primary)" stopOpacity={0.45} />
                    <stop offset="95%" stopColor="var(--q-primary)" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="x = " />} />
                <Area
                  type="monotone"
                  dataKey="density"
                  name="Density"
                  stroke={CHART_COLORS.primary}
                  strokeWidth={2.2}
                  fill="url(#ovDensityGrad)"
                />
              </AreaChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="Distribution Usage"
          subtitle="Variables across saved experiments"
          icon={GitCompare}
          accent="accent"
        >
          <ChartFrame height={280}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <BarChart data={distMix} layout="vertical" margin={{ top: 5, right: 16, left: 10, bottom: 5 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} horizontal={false} />
                <XAxis type="number" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis type="category" dataKey="name" width={80} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v} vars`} />} />
                <Bar dataKey="count" name="Variables" radius={[0, 6, 6, 0]}>
                  {distMix.map((_, idx) => (
                    <Cell key={idx} fill={CHART_COLORS.series[idx % CHART_COLORS.series.length]} />
                  ))}
                </Bar>
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      </div>

      {/* Quick Presets */}
      <GlassCard
        title="Ready-to-Run Quantitative Presets"
        subtitle="Load any canonical Monte Carlo model directly into Simulation Studio"
        icon={FlaskConical}
        accent="secondary"
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {EXAMPLE_EXPERIMENTS.slice(0, 6).map((preset) => (
            <button
              key={preset.id}
              type="button"
              onClick={() => {
                loadExperiment(preset);
                setActiveView("studio");
              }}
              className="flex flex-col justify-between rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] p-3.5 text-left hover:border-[var(--q-primary)] transition-all cursor-pointer"
            >
              <div>
                <div className="text-xs font-bold text-[var(--q-text)]">
                  {preset.name}
                </div>
                <p className="mt-1 text-[11px] text-[var(--q-text-muted)] line-clamp-2">
                  {preset.description}
                </p>
              </div>
              <div className="mt-3 flex items-center justify-between text-[10px] font-mono text-[var(--q-primary)]">
                <span>{preset.variables.length} vars · {preset.expressions.length} exprs</span>
                <span>Load →</span>
              </div>
            </button>
          ))}
        </div>
      </GlassCard>
    </div>
  );
};
