import React, { useEffect, useMemo, useState } from "react";
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from "recharts";
import { GitCompare, Sliders, TrendingUp, BarChart3 } from "lucide-react";
import { runSensitivityAnalysis, type SensitivityResult } from "@quanteon/core";
import { useSimulation } from "../context/SimulationContext";
import {
  GlassCard,
  StatTile,
  RangeControl,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

export const SensitivityAnalysisPage: React.FC = () => {
  const { model } = useSimulation();
  const [perturbation, setPerturbation] = useState(0.2);
  const [sensitivity, setSensitivity] = useState<SensitivityResult[]>([]);

  useEffect(() => {
    let active = true;
    const target = model.outputVariables[0]?.symbol || "output";
    runSensitivityAnalysis(model, target, perturbation)
      .then((res) => {
        if (active) setSensitivity(res);
      })
      .catch(() => {
        if (active) setSensitivity([]);
      });
    return () => {
      active = false;
    };
  }, [model, perturbation]);

  const tornadoRows = useMemo(() => {
    if (sensitivity.length === 0) return [];
    const rows = sensitivity.map((s) => {
      const pt =
        s.tornadoData.find((t) => t.parameter === s.variableId) ??
        s.tornadoData[0];
      const base = pt?.baseValue ?? 0;
      const lowDelta = pt ? pt.lowValue - base : 0;
      const highDelta = pt ? pt.highValue - base : 0;
      const sharePct =
        s.varianceContribution <= 1
          ? s.varianceContribution * 100
          : s.varianceContribution;
      return {
        symbol: s.variableId,
        name: s.variableName,
        lowDelta: Number(lowDelta.toFixed(4)),
        highDelta: Number(highDelta.toFixed(4)),
        correlation: Number(s.correlation.toFixed(3)),
        rankCorrelation: Number(s.rankCorrelation.toFixed(3)),
        variancePct: Number(sharePct.toFixed(1)),
      };
    });
    return rows.sort(
      (a, b) =>
        Math.abs(b.highDelta - b.lowDelta) - Math.abs(a.highDelta - a.lowDelta),
    );
  }, [sensitivity]);

  const topDriver = tornadoRows[0];

  return (
    <div className="flex flex-col gap-5">
      <div>
        <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
          Sensitivity & Tornado Analysis
        </h1>
        <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
          Live One-At-A-Time (OAT) perturbation, Pearson/Spearman rank correlations, and variance attribution via{" "}
          <code className="text-[var(--q-primary)]">@quanteon/core</code>.
        </p>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
        <StatTile
          label="Primary Variance Driver"
          value={topDriver ? topDriver.name : "—"}
          sublabel={topDriver ? `${topDriver.variancePct}% variance share` : "Add variables in Studio"}
          icon={TrendingUp}
          accent="primary"
        />
        <StatTile
          label="Top Correlation (r)"
          value={topDriver ? topDriver.correlation.toFixed(3) : "—"}
          sublabel={topDriver ? `Spearman ρ: ${topDriver.rankCorrelation.toFixed(3)}` : ""}
          icon={GitCompare}
          accent="secondary"
        />
        <StatTile
          label="Perturbation Band"
          value={`±${(perturbation * 100).toFixed(0)}%`}
          sublabel={`${tornadoRows.length} stochastic inputs analyzed`}
          icon={Sliders}
          accent="accent"
        />
      </div>

      <GlassCard title="Perturbation Bandwidth" icon={Sliders}>
        <RangeControl
          label="One-At-A-Time Parameter Shock (±%)"
          value={perturbation * 100}
          min={5}
          max={50}
          step={5}
          format={(v) => `±${v.toFixed(0)}%`}
          onChange={(v) => setPerturbation(v / 100)}
        />
      </GlassCard>

      <GlassCard
        title="Sensitivity Tornado Chart"
        subtitle="Low vs High output delta relative to baseline expectation"
        icon={BarChart3}
        accent="primary"
      >
        <ChartFrame height={320}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <BarChart data={tornadoRows} layout="vertical" margin={{ top: 10, right: 24, left: 20, bottom: 10 }}>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} horizontal={false} />
              <XAxis type="number" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <YAxis type="category" dataKey="name" width={110} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <Tooltip content={<GlassTooltip />} />
              <ReferenceLine x={0} stroke={CHART_COLORS.muted} strokeDasharray="3 3" />
              <Bar dataKey="lowDelta" name="Low Shock Δ" fill={CHART_COLORS.danger} radius={[4, 0, 0, 4]} />
              <Bar dataKey="highDelta" name="High Shock Δ" fill={CHART_COLORS.secondary} radius={[0, 4, 4, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>

      <GlassCard title="Parameter Importance & Correlation Matrix" icon={GitCompare} accent="accent">
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="border-b border-[var(--q-border)] text-[var(--q-text-muted)]">
                <th className="py-2.5 pr-4 font-semibold">Variable</th>
                <th className="py-2.5 pr-4 font-semibold">Pearson r</th>
                <th className="py-2.5 pr-4 font-semibold">Spearman ρ</th>
                <th className="py-2.5 pr-4 font-semibold">Variance Share</th>
                <th className="py-2.5 font-semibold">Low / High Δ</th>
              </tr>
            </thead>
            <tbody>
              {tornadoRows.map((row) => (
                <tr key={row.name} className="border-b border-[var(--q-border)]/50">
                  <td className="py-2.5 pr-4 font-semibold text-[var(--q-text)]">{row.name}</td>
                  <td className="py-2.5 pr-4 font-mono text-[var(--q-primary)]">{row.correlation}</td>
                  <td className="py-2.5 pr-4 font-mono text-[var(--q-accent)]">{row.rankCorrelation}</td>
                  <td className="py-2.5 pr-4 font-mono text-[var(--q-secondary)]">{row.variancePct}%</td>
                  <td className="py-2.5 font-mono text-[var(--q-text-muted)]">
                    {row.lowDelta >= 0 ? `+${row.lowDelta}` : row.lowDelta} /{" "}
                    {row.highDelta >= 0 ? `+${row.highDelta}` : row.highDelta}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </GlassCard>
    </div>
  );
};
