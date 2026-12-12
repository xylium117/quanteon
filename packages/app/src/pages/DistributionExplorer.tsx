import React, { useMemo, useState } from "react";
import {
  ResponsiveContainer,
  ComposedChart,
  Area,
  Line,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
} from "recharts";
import { BarChart3, Sigma, Sparkles } from "lucide-react";
import {
  ALL_DISTRIBUTIONS,
  getDistribution,
  createRNG,
  type DistributionType,
} from "@quanteon/core";
import {
  GlassCard,
  StatTile,
  RangeControl,
  PillTabs,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

export const DistributionExplorerPage: React.FC = () => {
  const [selected, setSelected] = useState<DistributionType>("normal");
  const [category, setCategory] = useState<"all" | "continuous" | "discrete">("all");
  const [params, setParams] = useState<Record<string, number>>({ mean: 0, stdDev: 1 });
  const [sampleSize, setSampleSize] = useState(4000);

  const distDef = useMemo(() => getDistribution(selected), [selected]);

  const filteredDists = useMemo(
    () =>
      ALL_DISTRIBUTIONS.filter((d) => category === "all" || d.category === category),
    [category],
  );

  const handleSelectDist = (type: DistributionType) => {
    setSelected(type);
    const def = getDistribution(type);
    if (def) {
      const defaults: Record<string, number> = {};
      for (const p of def.parameters) {
        defaults[p.name] = typeof p.defaultValue === "number" ? p.defaultValue : 0;
      }
      setParams(defaults);
    }
  };

  const { curveData, stats } = useMemo(() => {
    if (!distDef) return { curveData: [], stats: { mean: 0, std: 0, min: 0, max: 0 } };
    const rng = createRNG(42);
    const samples: number[] = [];
    for (let i = 0; i < sampleSize; i++) {
      const val = distDef.sample(params, rng);
      if (Number.isFinite(val)) samples.push(val);
    }
    if (samples.length === 0) return { curveData: [], stats: { mean: 0, std: 0, min: 0, max: 0 } };
    samples.sort((a, b) => a - b);

    const mean = samples.reduce((a, b) => a + b, 0) / samples.length;
    const variance =
      samples.reduce((a, b) => a + (b - mean) ** 2, 0) / samples.length;
    const lo = samples[Math.floor(samples.length * 0.01)] ?? samples[0]!;
    const hi = samples[Math.floor(samples.length * 0.99)] ?? samples[samples.length - 1]!;
    const bins = 32;
    const width = (hi - lo) / bins || 1;
    const counts = new Array<number>(bins).fill(0);
    for (const s of samples) {
      if (s < lo || s > hi) continue;
      const b = Math.min(bins - 1, Math.floor((s - lo) / width));
      counts[b]!++;
    }

    let cum = 0;
    const rows = counts.map((c, i) => {
      const x = lo + (i + 0.5) * width;
      const empDensity = c / (samples.length * width);
      const theoPdf = distDef.pdf ? distDef.pdf(x, params) : empDensity;
      cum += c;
      return {
        x: Number(x.toFixed(2)),
        empirical: Number(empDensity.toFixed(4)),
        theoretical: Number((Number.isFinite(theoPdf) ? theoPdf : empDensity).toFixed(4)),
        cdf: Number(((cum / samples.length) * 100).toFixed(1)),
      };
    });

    return {
      curveData: rows,
      stats: { mean, std: Math.sqrt(variance), min: samples[0]!, max: samples[samples.length - 1]! },
    };
  }, [distDef, params, sampleSize]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Probability Distribution Explorer
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Compare analytical PDFs against live Xoshiro256** Monte Carlo samples across all {ALL_DISTRIBUTIONS.length} distributions.
          </p>
        </div>
        <PillTabs
          tabs={[
            { id: "all", label: "All" },
            { id: "continuous", label: "Continuous" },
            { id: "discrete", label: "Discrete" },
          ]}
          active={category}
          onChange={setCategory}
        />
      </div>

      {/* Distribution Chips */}
      <div className="flex flex-wrap gap-2">
        {filteredDists.map((d) => {
          const active = d.type === selected;
          return (
            <button
              key={d.type}
              type="button"
              onClick={() => handleSelectDist(d.type)}
              className={`rounded-xl border px-3 py-1.5 text-xs font-semibold transition-all cursor-pointer ${
                active
                  ? "border-[var(--q-primary)] bg-[var(--q-primary)] text-slate-950 q-neon-glow"
                  : "q-glass text-[var(--q-text-muted)] hover:text-[var(--q-text)] hover:border-[var(--q-border-strong)]"
              }`}
            >
              {d.name}
            </button>
          );
        })}
      </div>

      {/* KPIs */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile label="Empirical Mean" value={stats.mean.toFixed(4)} icon={Sigma} accent="primary" />
        <StatTile label="Empirical StdDev" value={stats.std.toFixed(4)} icon={BarChart3} accent="secondary" />
        <StatTile label="Sample Min" value={stats.min.toFixed(3)} icon={Sparkles} accent="accent" />
        <StatTile label="Sample Max" value={stats.max.toFixed(3)} icon={Sparkles} accent="warning" />
      </div>

      {/* Parameter Sliders */}
      {distDef && (
        <GlassCard
          title={`${distDef.name} Parameters`}
          subtitle={distDef.description}
          icon={Sparkles}
        >
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
            {distDef.parameters
              .filter((p) => typeof p.defaultValue === "number")
              .map((p) => (
              <RangeControl
                key={p.name}
                label={p.label}
                value={params[p.name] ?? (typeof p.defaultValue === "number" ? p.defaultValue : 0)}
                min={p.min ?? -10}
                max={p.max ?? 20}
                step={p.step ?? 0.1}
                format={(v) => v.toFixed(2)}
                onChange={(v) => setParams((prev) => ({ ...prev, [p.name]: v }))}
              />
            ))}
            <RangeControl
              label="Monte Carlo Samples"
              value={sampleSize}
              min={500}
              max={20000}
              step={500}
              format={(v) => v.toLocaleString()}
              onChange={setSampleSize}
            />
          </div>
        </GlassCard>
      )}

      {/* Charts */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="Empirical Histogram vs Analytical PDF"
          subtitle="Direct overlay verifying generator fidelity"
          icon={BarChart3}
          accent="primary"
        >
          <ChartFrame height={310}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <ComposedChart data={curveData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="x = " />} />
                <Bar dataKey="empirical" name="Empirical Density" fill={CHART_COLORS.primary} fillOpacity={0.45} radius={[4, 4, 0, 0]} />
                <Line type="monotone" dataKey="theoretical" name="Analytical PDF" stroke={CHART_COLORS.warning} strokeWidth={2.4} dot={false} />
              </ComposedChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="Cumulative Distribution Function (CDF %)"
          subtitle="Empirical P(X ≤ x) curve"
          icon={Sigma}
          accent="secondary"
        >
          <ChartFrame height={310}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <ComposedChart data={curveData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <defs>
                  <linearGradient id="distCdfGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="var(--q-secondary)" stopOpacity={0.4} />
                    <stop offset="95%" stopColor="var(--q-secondary)" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                <Tooltip content={<GlassTooltip labelPrefix="x = " valueFormatter={(v) => `${v}%`} />} />
                <Area type="monotone" dataKey="cdf" name="CDF (%)" stroke={CHART_COLORS.secondary} strokeWidth={2.3} fill="url(#distCdfGrad)" />
              </ComposedChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      </div>
    </div>
  );
};
