/**
 * Distribution Explorer - Dedicated Interactive Probability Laboratory
 */

import React, { useState, useMemo } from "react";
import {
  ALL_DISTRIBUTIONS,
  getDistribution,
  DISTRIBUTION_MATH,
} from "../distributions";
import type { DistributionType } from "../types";
import {
  ResponsiveContainer,
  LineChart,
  Line,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
} from "recharts";
import { QUANTEON_COLORS } from "../components/charts/chartUtils";
import { createRNG } from "../random/rng";
import {
  Sparkles,
  Play,
  Sliders,
  BookOpen,
  Layers,
  Zap,
  BarChart3,
  Sigma,
  Download,
  RotateCcw,
} from "lucide-react";
import { MetricCard, QuickActionCard } from "../components/dashboard";

export const DistributionExplorerPage: React.FC = () => {
  const [selectedType, setSelectedType] = useState<DistributionType>("normal");
  const [categoryFilter, setCategoryFilter] = useState<
    "all" | "continuous" | "discrete"
  >("all");

  const distDef = getDistribution(selectedType);
  const mathMeta = DISTRIBUTION_MATH[selectedType];

  // Distribution parameters state
  const [params, setParams] = useState<Record<string, number>>(() => {
    const p: Record<string, number> = {};
    for (const param of distDef.parameters) {
      if (typeof param.defaultValue === "number") {
        p[param.name] = param.defaultValue;
      }
    }
    return p;
  });

  // Sample generation state
  const [sampleCount, setSampleCount] = useState<number>(5000);
  const [generatedHistogram, setGeneratedHistogram] = useState<Array<{
    x: number;
    density: number;
  }> | null>(null);

  // When changing distribution, reset parameters
  const handleSelectDistribution = (type: DistributionType) => {
    setSelectedType(type);
    const d = getDistribution(type);
    const p: Record<string, number> = {};
    for (const param of d.parameters) {
      if (typeof param.defaultValue === "number") {
        p[param.name] = param.defaultValue;
      }
    }
    setParams(p);
    setGeneratedHistogram(null);
  };

  // Compute theoretical PDF and CDF curves over dynamic support interval
  const curveData = useMemo(() => {
    const mean = distDef.mean(params);
    const variance = distDef.variance(params);
    const std = Math.sqrt(Math.max(1e-4, isNaN(variance) ? 1 : variance));

    let minX = isNaN(mean) ? 0 : mean - 3.5 * std;
    let maxX = isNaN(mean) ? 10 : mean + 3.5 * std;

    if (
      distDef.type === "exponential" ||
      distDef.type === "gamma" ||
      distDef.type === "chi-square" ||
      distDef.type === "weibull" ||
      distDef.type === "lognormal" ||
      distDef.type === "f-distribution"
    ) {
      minX = Math.max(0, minX);
      if (maxX <= minX) maxX = minX + 5;
    } else if (distDef.type === "beta") {
      minX = 0;
      maxX = 1;
    } else if (distDef.type === "uniform") {
      minX = (params.min ?? 0) - 0.5 * ((params.max ?? 1) - (params.min ?? 0));
      maxX = (params.max ?? 1) + 0.5 * ((params.max ?? 1) - (params.min ?? 0));
    } else if (distDef.category === "discrete") {
      minX = Math.max(0, Math.floor(minX));
      maxX = Math.ceil(maxX);
    }

    const numPoints =
      distDef.category === "discrete"
        ? Math.min(40, Math.max(10, Math.round(maxX - minX + 1)))
        : 100;
    const step = (maxX - minX) / (numPoints - 1);
    const points = [];

    for (let i = 0; i < numPoints; i++) {
      const x = distDef.category === "discrete" ? minX + i : minX + i * step;
      const pdfVal = distDef.pdf ? distDef.pdf(x, params) : 0;
      const cdfVal = distDef.cdf ? distDef.cdf(x, params) : 0;

      points.push({
        x: Number(x.toFixed(2)),
        pdf: Number(pdfVal.toFixed(4)),
        cdf: Number(cdfVal.toFixed(4)),
      });
    }

    return points;
  }, [distDef, params]);

  // Generate live samples to test against theoretical curve
  const handleGenerateSamples = () => {
    const rng = createRNG();
    const samples = new Float64Array(sampleCount);
    for (let i = 0; i < sampleCount; i++) {
      samples[i] = distDef.sample(params, rng);
    }

    // Bin samples
    let min = Infinity,
      max = -Infinity;
    for (let i = 0; i < sampleCount; i++) {
      if (samples[i] < min) min = samples[i];
      if (samples[i] > max) max = samples[i];
    }

    const numBins = 30;
    const binWidth = (max - min) / numBins;
    const counts = new Array(numBins).fill(0);

    for (let i = 0; i < sampleCount; i++) {
      let b = Math.floor((samples[i] - min) / binWidth);
      if (b >= numBins) b = numBins - 1;
      if (b < 0) b = 0;
      counts[b]++;
    }

    const hist = [];
    for (let i = 0; i < numBins; i++) {
      hist.push({
        x: Number((min + (i + 0.5) * binWidth).toFixed(2)),
        density: Number((counts[i] / (sampleCount * binWidth)).toFixed(4)),
      });
    }

    setGeneratedHistogram(hist);
  };

  const filteredDistributions = ALL_DISTRIBUTIONS.filter(
    (d) => categoryFilter === "all" || d.category === categoryFilter,
  );

  return (
    <div className="flex flex-col lg:flex-row h-[calc(100vh-3.5rem)] w-full overflow-hidden bg-quanteon-bg">
      {/* ========================================================================= */}
      {/* LEFT: Distribution Catalog */}
      {/* ========================================================================= */}
      <aside className="w-full lg:w-72 border-r border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto">
        <div className="p-4 border-b border-quanteon-border flex flex-col gap-3">
          <div className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-quanteon-primary" />
            <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
              Distributions
            </h2>
          </div>

          {/* Category Filter */}
          <div className="grid grid-cols-3 gap-1 bg-quanteon-bg p-1 rounded-lg border border-quanteon-border text-[11px]">
            {(["all", "continuous", "discrete"] as const).map((cat) => (
              <button
                key={cat}
                type="button"
                onClick={() => setCategoryFilter(cat)}
                className={`py-1 rounded capitalize font-medium transition-colors ${
                  categoryFilter === cat
                    ? "bg-quanteon-primary text-quanteon-bg font-bold"
                    : "text-quanteon-text-secondary hover:text-quanteon-text-primary"
                }`}
              >
                {cat}
              </button>
            ))}
          </div>
        </div>

        {/* Distribution List */}
        <div className="p-2 flex flex-col gap-1">
          {filteredDistributions.map((d) => {
            const isSelected = d.type === selectedType;
            return (
              <button
                key={d.type}
                type="button"
                onClick={() => handleSelectDistribution(d.type)}
                className={`flex items-center justify-between p-2.5 rounded-lg text-left text-xs transition-all border ${
                  isSelected
                    ? "bg-quanteon-primary/15 border-quanteon-primary/40 text-quanteon-text-primary font-semibold shadow-sm"
                    : "bg-transparent border-transparent hover:bg-quanteon-bg-elevated text-quanteon-text-secondary"
                }`}
              >
                <span>{d.name}</span>
                <span className="text-[10px] font-mono uppercase px-1.5 py-0.5 rounded bg-quanteon-bg border border-quanteon-border text-quanteon-text-secondary">
                  {d.category[0]}
                </span>
              </button>
            );
          })}
        </div>
      </aside>

      {/* ========================================================================= */}
      {/* CENTER: Interactive Charts & Sliders */}
      {/* ========================================================================= */}
      <main className="flex-1 flex flex-col h-full overflow-y-auto p-6 gap-6">
        {/* Title and Controls */}
        <div className="flex flex-wrap items-center justify-between gap-4 border-b border-quanteon-border pb-4">
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-xl font-bold text-quanteon-text-primary">
                {distDef.name} Distribution
              </h1>
              <span className="rounded-full bg-quanteon-primary/10 px-2 py-0.5 text-xs text-quanteon-primary border border-quanteon-primary/30 capitalize">
                {distDef.category}
              </span>
            </div>
            <p className="text-xs text-quanteon-text-secondary mt-1 max-w-xl">
              {distDef.description}
            </p>
          </div>

          {/* Summary Metrics */}
          <div className="flex-1 md:hidden" />
          <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-3 hidden md:grid">
            <MetricCard
              value={ALL_DISTRIBUTIONS.length}
              label="Distributions"
              icon={Layers}
              color="primary"
            />
            <MetricCard
              value={
                ALL_DISTRIBUTIONS.filter((d) => d.category === "continuous")
                  .length
              }
              label="Continuous"
              icon={Zap}
              color="secondary"
            />
            <MetricCard
              value={
                ALL_DISTRIBUTIONS.filter((d) => d.category === "discrete")
                  .length
              }
              label="Discrete"
              icon={BarChart3}
              color="highlight"
            />
            <MetricCard
              value={distDef.parameters.length}
              label="Parameters"
              icon={Sliders}
              color="warning"
            />
            <MetricCard
              value={
                isNaN(distDef.mean(params))
                  ? "—"
                  : distDef.mean(params).toFixed(2)
              }
              label="E[X]"
              icon={Sigma}
              color="success"
            />
            <MetricCard
              value={
                isNaN(distDef.variance(params))
                  ? "—"
                  : distDef.variance(params).toFixed(2)
              }
              label="Var(X)"
              icon={Sigma}
              color="error"
            />
          </div>

          {/* Quick Actions */}
          <div className="flex flex-wrap gap-2 hidden md:flex">
            <QuickActionCard
              icon={Play}
              title="Sample Points"
              description={`${sampleCount.toLocaleString()} draws`}
              color="primary"
              size="sm"
              onClick={handleGenerateSamples}
            />
            <QuickActionCard
              icon={Download}
              title="Export Data"
              description="CSV / JSON"
              color="secondary"
              size="sm"
              onClick={() => {
                // Export
              }}
            />
            <QuickActionCard
              icon={RotateCcw}
              title="Fit to Data"
              description="MLE estimation"
              color="warning"
              size="sm"
              onClick={() => {
                // MLE fit
              }}
            />
            <QuickActionCard
              icon={Sparkles}
              title="Compare"
              description="Side-by-side"
              color="highlight"
              size="sm"
              onClick={() => {
                // Compare
              }}
            />
          </div>

          {/* Sample Generator Button */}
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleGenerateSamples}
              className="flex items-center gap-1.5 rounded-xl bg-quanteon-primary/15 text-quanteon-primary border border-quanteon-primary/30 px-3.5 py-2 text-xs font-semibold hover:bg-quanteon-primary hover:text-quanteon-bg transition-all active:scale-95"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span>Sample {sampleCount.toLocaleString()} Points</span>
            </button>
          </div>
        </div>

        {/* Interactive Parameter Sliders */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-4">
          <div className="flex items-center gap-2">
            <Sliders className="h-4 w-4 text-quanteon-primary" />
            <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
              Interactive Parameter Controls
            </h3>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {distDef.parameters.map((p) => {
              const currentVal = params[p.name] ?? p.defaultValue;
              const isNum = typeof currentVal === "number";

              return (
                <div
                  key={p.name}
                  className="flex flex-col gap-1.5 bg-quanteon-bg p-3 rounded-lg border border-quanteon-border"
                >
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium text-quanteon-text-primary">
                      {p.label}
                    </span>
                    <span className="font-mono text-quanteon-primary font-bold text-sm">
                      {isNum ? currentVal : JSON.stringify(currentVal)}
                    </span>
                  </div>

                  {isNum && (
                    <div className="flex items-center gap-3">
                      <input
                        type="range"
                        min={p.min ?? (currentVal > 10 ? 0 : -20)}
                        max={p.max ?? (currentVal > 10 ? currentVal * 3 : 20)}
                        step={
                          p.step ??
                          (Number.isInteger(p.defaultValue) ? 1 : 0.05)
                        }
                        value={currentVal}
                        onChange={(e) =>
                          setParams((prev) => ({
                            ...prev,
                            [p.name]: parseFloat(e.target.value),
                          }))
                        }
                        className="flex-1 accent-quanteon-primary cursor-pointer"
                      />
                      <input
                        type="number"
                        value={currentVal}
                        step={p.step ?? 0.1}
                        onChange={(e) =>
                          setParams((prev) => ({
                            ...prev,
                            [p.name]: parseFloat(e.target.value) || 0,
                          }))
                        }
                        className="w-18 rounded bg-quanteon-bg-elevated px-2 py-1 text-xs font-mono text-right text-quanteon-text-primary border border-quanteon-border"
                      />
                    </div>
                  )}
                  <span className="text-[10px] text-quanteon-text-secondary">
                    {p.description}
                  </span>
                </div>
              );
            })}
          </div>
        </div>

        {/* Charts: PDF / PMF and CDF */}
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-6">
          {/* PDF / PMF Curve */}
          <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
            <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
              {distDef.category === "continuous"
                ? "Probability Density Function (PDF)"
                : "Probability Mass Function (PMF)"}
            </h3>

            <div className="h-64 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart
                  data={curveData}
                  margin={{ top: 10, right: 20, left: 0, bottom: 20 }}
                >
                  <CartesianGrid
                    strokeDasharray="3 3"
                    stroke="#253247"
                    opacity={0.6}
                  />
                  <XAxis
                    dataKey="x"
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
                    formatter={(val) => [
                      Number(val).toFixed(4),
                      "Density f(x)",
                    ]}
                    labelFormatter={(l) => `x = ${l}`}
                  />
                  <Line
                    type="monotone"
                    dataKey="pdf"
                    stroke={QUANTEON_COLORS.primary}
                    strokeWidth={2.5}
                    dot={distDef.category === "discrete"}
                    isAnimationActive={false}
                  />
                </LineChart>
              </ResponsiveContainer>
            </div>
          </div>

          {/* CDF Curve */}
          <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
            <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
              Cumulative Distribution Function F(x) = P(X ≤ x)
            </h3>

            <div className="h-64 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart
                  data={curveData}
                  margin={{ top: 10, right: 20, left: 0, bottom: 20 }}
                >
                  <CartesianGrid
                    strokeDasharray="3 3"
                    stroke="#253247"
                    opacity={0.6}
                  />
                  <XAxis
                    dataKey="x"
                    stroke="#91A0B5"
                    tick={{ fill: "#91A0B5", fontSize: 11 }}
                  />
                  <YAxis
                    stroke="#91A0B5"
                    tick={{ fill: "#91A0B5", fontSize: 11 }}
                    domain={[0, 1]}
                  />
                  <Tooltip
                    contentStyle={{
                      backgroundColor: "#141C2A",
                      borderColor: "#253247",
                      borderRadius: "8px",
                      color: "#EDF2FA",
                      fontSize: "12px",
                    }}
                    formatter={(val) => [
                      `${(Number(val) * 100).toFixed(2)}%`,
                      "P(X ≤ x)",
                    ]}
                    labelFormatter={(l) => `x = ${l}`}
                  />
                  <Line
                    type="monotone"
                    dataKey="cdf"
                    stroke={QUANTEON_COLORS.secondary}
                    strokeWidth={2.5}
                    dot={false}
                    isAnimationActive={false}
                  />
                </LineChart>
              </ResponsiveContainer>
            </div>
          </div>
        </div>

        {/* Empirical Samples Histogram if generated */}
        {generatedHistogram && (
          <div className="flex flex-col gap-3 rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-bold text-quanteon-text-primary uppercase tracking-wider">
                Empirical Sampled Distribution vs Theoretical Form (N ={" "}
                {sampleCount.toLocaleString()})
              </h3>
              <span className="text-xs text-quanteon-secondary font-mono">
                Simulated
              </span>
            </div>

            <div className="h-60 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart
                  data={generatedHistogram}
                  margin={{ top: 10, right: 20, left: 0, bottom: 20 }}
                >
                  <CartesianGrid
                    strokeDasharray="3 3"
                    stroke="#253247"
                    opacity={0.6}
                  />
                  <XAxis
                    dataKey="x"
                    stroke="#91A0B5"
                    tick={{ fill: "#91A0B5", fontSize: 10 }}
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
                  <Bar dataKey="density" fill="#6C8CFF" radius={[3, 3, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </div>
        )}
      </main>

      {/* ========================================================================= */}
      {/* RIGHT: Mathematical Properties & Formulas */}
      {/* ========================================================================= */}
      <aside className="w-full lg:w-80 border-l border-quanteon-border bg-quanteon-bg-secondary flex flex-col h-full shrink-0 overflow-y-auto p-4 gap-5">
        <div className="flex items-center gap-2 border-b border-quanteon-border pb-3">
          <BookOpen className="h-4 w-4 text-quanteon-primary" />
          <h2 className="text-sm font-bold text-quanteon-text-primary uppercase tracking-wider">
            Mathematical Properties
          </h2>
        </div>

        {/* Expected Value & Variance */}
        <div className="flex flex-col gap-2">
          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col gap-0.5">
            <span className="text-[11px] text-quanteon-text-secondary">
              Expected Value E[X]
            </span>
            <span className="text-base font-bold font-mono text-quanteon-primary">
              {isNaN(distDef.mean(params))
                ? "Undefined"
                : distDef.mean(params).toFixed(4)}
            </span>
            <span className="text-[10px] font-mono text-quanteon-text-secondary/70">
              {mathMeta.meanFormula}
            </span>
          </div>

          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col gap-0.5">
            <span className="text-[11px] text-quanteon-text-secondary">
              Variance Var(X)
            </span>
            <span className="text-base font-bold font-mono text-quanteon-secondary">
              {isNaN(distDef.variance(params))
                ? "Undefined"
                : distDef.variance(params).toFixed(4)}
            </span>
            <span className="text-[10px] font-mono text-quanteon-text-secondary/70">
              {mathMeta.varianceFormula}
            </span>
          </div>

          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col gap-0.5">
            <span className="text-[11px] text-quanteon-text-secondary">
              Domain / Support
            </span>
            <span className="text-sm font-mono text-quanteon-highlight font-semibold">
              {mathMeta.supportFormula}
            </span>
          </div>
        </div>

        {/* Mathematical Formulas (LaTeX) */}
        <div className="flex flex-col gap-2 border-t border-quanteon-border pt-3">
          <span className="text-xs font-semibold text-quanteon-text-primary uppercase">
            Formulation & Density
          </span>
          <div className="rounded-lg bg-quanteon-bg p-3 border border-quanteon-border flex flex-col gap-2 text-xs font-mono">
            <div className="flex flex-col gap-1">
              <span className="text-[10px] text-quanteon-text-secondary font-sans uppercase">
                Density / Mass Function:
              </span>
              <code className="text-quanteon-text-primary text-[11px] bg-quanteon-bg-elevated p-1.5 rounded break-all">
                {mathMeta.latexPdf}
              </code>
            </div>

            <div className="flex flex-col gap-1">
              <span className="text-[10px] text-quanteon-text-secondary font-sans uppercase">
                Cumulative Function:
              </span>
              <code className="text-quanteon-text-primary text-[11px] bg-quanteon-bg-elevated p-1.5 rounded break-all">
                {mathMeta.latexCdf}
              </code>
            </div>
          </div>
        </div>

        {/* Practical Example Applications */}
        <div className="flex flex-col gap-2 border-t border-quanteon-border pt-3">
          <span className="text-xs font-semibold text-quanteon-text-primary uppercase">
            Practical Applications
          </span>
          <ul className="flex flex-col gap-1.5 text-xs text-quanteon-text-secondary">
            {mathMeta.exampleUseCases.map((useCase, idx) => (
              <li
                key={idx}
                className="flex items-start gap-2 bg-quanteon-bg/60 p-2 rounded border border-quanteon-border/60"
              >
                <span className="text-quanteon-primary font-bold">•</span>
                <span>{useCase}</span>
              </li>
            ))}
          </ul>
        </div>
      </aside>
    </div>
  );
};
