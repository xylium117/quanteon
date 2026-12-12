import React, { useMemo, useState } from "react";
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
  ReferenceLine,
} from "recharts";
import { Shield, AlertTriangle, Activity, Play } from "lucide-react";
import { analyzeRisk, createRNG } from "@quanteon/core";
import { useSimulation } from "../context/SimulationContext";
import {
  GlassCard,
  StatTile,
  RangeControl,
  NeonButton,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

export const RiskAnalysisPage: React.FC = () => {
  const { results, runSimulation } = useSimulation();
  const [threshold, setThreshold] = useState(0);

  const samples = useMemo(() => {
    const out = results?.outputs[0];
    if (out?.samples?.length) return Array.from(out.samples);
    // Fallback realistic heavy-tailed P&L distribution so charts always render immediately
    const rng = createRNG(99);
    const gauss = (m: number, s: number) =>
      m + s * Math.sqrt(-2 * Math.log(Math.max(1e-9, rng()))) * Math.cos(2 * Math.PI * rng());
    const arr: number[] = [];
    for (let i = 0; i < 4000; i++) {
      const z = gauss(0.06, 0.22);
      const jump = rng() < 0.04 ? gauss(-0.35, 0.15) : 0;
      arr.push(z + jump);
    }
    return arr;
  }, [results]);

  const risk90 = useMemo(() => analyzeRisk(samples, 0.9), [samples]);
  const risk95 = useMemo(() => analyzeRisk(samples, 0.95), [samples]);
  const risk99 = useMemo(() => analyzeRisk(samples, 0.99), [samples]);
  const probBelowThreshold = useMemo(
    () => samples.filter((x) => x < threshold).length / Math.max(1, samples.length),
    [samples, threshold],
  );

  const exceedanceData = useMemo(() => {
    const sorted = [...samples].sort((a, b) => a - b);
    const n = sorted.length;
    const pts = 40;
    return Array.from({ length: pts }, (_, i) => {
      const idx = Math.floor((i / (pts - 1)) * (n - 1));
      const x = sorted[idx]!;
      const probLoss = ((idx + 1) / n) * 100;
      return {
        x: Number(x.toFixed(3)),
        prob: Number(probLoss.toFixed(2)),
      };
    });
  }, [samples]);

  const varComparison = useMemo(
    () => [
      { metric: "VaR 90%", value: Number(Math.abs(risk90.var.var).toFixed(4)) },
      { metric: "VaR 95%", value: Number(Math.abs(risk95.var.var).toFixed(4)) },
      { metric: "CVaR 95%", value: Number(Math.abs(risk95.cvar.cvar).toFixed(4)) },
      { metric: "VaR 99%", value: Number(Math.abs(risk99.var.var).toFixed(4)) },
      { metric: "CVaR 99%", value: Number(Math.abs(risk99.cvar.cvar).toFixed(4)) },
    ],
    [risk90, risk95, risk99],
  );

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Tail Risk & Value-at-Risk (VaR / CVaR) Analytics
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Live <code className="text-[var(--q-primary)]">@quanteon/core</code>{" "}
            <code>analyzeRisk</code> — coherent Expected Shortfall, quantile tail risk, and exceedance curves.
          </p>
        </div>
        <NeonButton onClick={runSimulation}>
          <Play className="h-3.5 w-3.5 fill-current" />
          Refresh From Active Simulation
        </NeonButton>
      </div>

      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="VaR (95%)"
          value={risk95.var.var.toFixed(4)}
          sublabel="5th percentile loss threshold"
          icon={Shield}
          accent="warning"
        />
        <StatTile
          label="CVaR / ES (95%)"
          value={risk95.cvar.cvar.toFixed(4)}
          sublabel="Conditional tail expectation"
          icon={AlertTriangle}
          accent="danger"
        />
        <StatTile
          label="VaR (99%)"
          value={risk99.var.var.toFixed(4)}
          sublabel={`CVaR 99%: ${risk99.cvar.cvar.toFixed(4)}`}
          icon={Activity}
          accent="danger"
        />
        <StatTile
          label="Prob(X < Threshold)"
          value={`${(probBelowThreshold * 100).toFixed(2)}%`}
          sublabel={`Threshold = ${threshold.toFixed(2)}`}
          icon={Shield}
          accent="primary"
        />
      </div>

      <GlassCard title="Loss Threshold Probe" icon={Shield}>
        <RangeControl
          label="Target Loss Threshold"
          value={threshold}
          min={-1}
          max={1}
          step={0.05}
          format={(v) => v.toFixed(2)}
          onChange={setThreshold}
        />
      </GlassCard>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="VaR vs Expected Shortfall (CVaR) Magnitude"
          subtitle="Tail severity across 90%, 95%, and 99% confidence levels"
          icon={AlertTriangle}
          accent="danger"
        >
          <ChartFrame height={300}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <BarChart data={varComparison} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="metric" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip />} />
                <Bar dataKey="value" name="Tail Risk Magnitude" fill={CHART_COLORS.danger} radius={[6, 6, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="Cumulative Tail Probability Curve P(X ≤ x)"
          subtitle="Left-tail distribution showing 95% VaR cutoff"
          icon={Activity}
          accent="primary"
        >
          <ChartFrame height={300}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <AreaChart data={exceedanceData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <defs>
                  <linearGradient id="riskTailGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="var(--q-danger)" stopOpacity={0.4} />
                    <stop offset="95%" stopColor="var(--q-danger)" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="x" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                <Tooltip content={<GlassTooltip labelPrefix="x = " valueFormatter={(v) => `${v}%`} />} />
                <ReferenceLine y={5} stroke={CHART_COLORS.warning} strokeDasharray="4 4" />
                <Area type="monotone" dataKey="prob" name="Tail Prob (%)" stroke={CHART_COLORS.danger} strokeWidth={2.2} fill="url(#riskTailGrad)" />
              </AreaChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      </div>
    </div>
  );
};
