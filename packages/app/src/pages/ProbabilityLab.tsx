import React, { useMemo, useState } from "react";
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
  ReferenceLine,
} from "recharts";
import { Layers, RotateCcw, Sparkles, TrendingUp, BarChart3 } from "lucide-react";
import { createRNG } from "@quanteon/core";
import {
  GlassCard,
  StatTile,
  RangeControl,
  PillTabs,
  NeonButton,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

type LabMode = "lln" | "clt" | "walk" | "monty";

export const ProbabilityLabPage: React.FC = () => {
  const [mode, setMode] = useState<LabMode>("lln");
  const [trials, setTrials] = useState(500);
  const [sampleN, setSampleN] = useState(12);
  const [seed, setSeed] = useState(42);

  const llnData = useMemo(() => {
    const rng = createRNG(seed);
    let sum = 0;
    const rows: { n: number; mean: number }[] = [];
    const stride = Math.max(1, Math.floor(trials / 120));
    for (let i = 1; i <= trials; i++) {
      sum += rng() < 0.5 ? 1 : 0;
      if (i % stride === 0 || i === trials) {
        rows.push({ n: i, mean: Number((sum / i).toFixed(4)) });
      }
    }
    return rows;
  }, [trials, seed]);

  const cltData = useMemo(() => {
    const rng = createRNG(seed);
    const means: number[] = [];
    for (let t = 0; t < trials; t++) {
      let s = 0;
      for (let k = 0; k < sampleN; k++) s += rng();
      means.push(s / sampleN);
    }
    const bins = 24;
    const counts = new Array<number>(bins).fill(0);
    for (const m of means) {
      const b = Math.min(bins - 1, Math.floor(m * bins));
      counts[b]!++;
    }
    return counts.map((c, i) => ({
      bucket: ((i + 0.5) / bins).toFixed(2),
      count: c,
    }));
  }, [trials, sampleN, seed]);

  const walkData = useMemo(() => {
    const rng = createRNG(seed);
    let p1 = 0;
    let p2 = 0;
    let p3 = 0;
    const steps = Math.min(300, trials);
    return Array.from({ length: steps }, (_, i) => {
      p1 += rng() < 0.5 ? 1 : -1;
      p2 += rng() < 0.5 ? 1 : -1;
      p3 += rng() < 0.5 ? 1 : -1;
      return { step: i + 1, path1: p1, path2: p2, path3: p3 };
    });
  }, [trials, seed]);

  const montyData = useMemo(() => {
    const rng = createRNG(seed);
    let stayWins = 0;
    let switchWins = 0;
    for (let i = 0; i < trials; i++) {
      const car = Math.floor(rng() * 3);
      const pick = Math.floor(rng() * 3);
      if (pick === car) stayWins++;
      else switchWins++;
    }
    return [
      { strategy: "Stay (Theory 33.3%)", winRate: Number(((stayWins / trials) * 100).toFixed(2)) },
      { strategy: "Switch (Theory 66.7%)", winRate: Number(((switchWins / trials) * 100).toFixed(2)) },
    ];
  }, [trials, seed]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Interactive Probability Laboratory
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Explore foundational stochastic theorems powered by deterministic Xoshiro256** PRNG.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <PillTabs
            tabs={[
              { id: "lln", label: "Law of Large Numbers" },
              { id: "clt", label: "Central Limit Theorem" },
              { id: "walk", label: "Random Walk" },
              { id: "monty", label: "Monty Hall" },
            ]}
            active={mode}
            onChange={setMode}
          />
          <NeonButton variant="secondary" size="sm" onClick={() => setSeed((s) => s + 9)}>
            <RotateCcw className="h-3.5 w-3.5" />
            Reseed
          </NeonButton>
        </div>
      </div>

      <GlassCard title="Experiment Controls" icon={Layers}>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <RangeControl
            label="Number of Trials"
            value={trials}
            min={50}
            max={5000}
            step={50}
            format={(v) => v.toLocaleString()}
            onChange={setTrials}
          />
          {mode === "clt" && (
            <RangeControl
              label="Sample Size per Mean (n)"
              value={sampleN}
              min={1}
              max={40}
              step={1}
              onChange={setSampleN}
            />
          )}
        </div>
      </GlassCard>

      {mode === "lln" && (
        <>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
            <StatTile
              label="Final Sample Proportion"
              value={llnData[llnData.length - 1]?.mean.toFixed(4) ?? "0.5000"}
              icon={TrendingUp}
              accent="primary"
            />
            <StatTile label="Theoretical Expectation" value="0.5000" icon={Sparkles} accent="secondary" />
            <StatTile
              label="Absolute Error"
              value={Math.abs((llnData[llnData.length - 1]?.mean ?? 0.5) - 0.5).toFixed(4)}
              icon={BarChart3}
              accent="accent"
            />
          </div>
          <GlassCard title="Law of Large Numbers Convergence" icon={TrendingUp}>
            <ChartFrame height={340}>
              <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
                <LineChart data={llnData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                  <XAxis dataKey="n" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <YAxis domain={[0, 1]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                  <Tooltip content={<GlassTooltip labelPrefix="Trial #" />} />
                  <ReferenceLine y={0.5} stroke={CHART_COLORS.secondary} strokeDasharray="4 4" />
                  <Line type="monotone" dataKey="mean" name="Running Mean" stroke={CHART_COLORS.primary} strokeWidth={2.2} dot={false} />
                </LineChart>
              </ResponsiveContainer>
            </ChartFrame>
          </GlassCard>
        </>
      )}

      {mode === "clt" && (
        <GlassCard
          title={`Central Limit Theorem (Uniform[0,1] Sample Means, n = ${sampleN})`}
          subtitle="Even uniform variables converge rapidly to a Gaussian bell curve as n increases"
          icon={BarChart3}
          accent="accent"
        >
          <ChartFrame height={340}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <BarChart data={cltData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="bucket" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="Mean ≈ " />} />
                <Bar dataKey="count" name="Frequency" fill={CHART_COLORS.accent} radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      )}

      {mode === "walk" && (
        <GlassCard
          title="3 Symmetric 1D Random Walk Trajectories"
          subtitle="Brownian scaling: E[|S_t|] ∝ √t"
          icon={TrendingUp}
          accent="primary"
        >
          <ChartFrame height={340}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <LineChart data={walkData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="step" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="Step " />} />
                <ReferenceLine y={0} stroke={CHART_COLORS.muted} strokeDasharray="3 3" />
                <Line type="monotone" dataKey="path1" name="Path 1" stroke={CHART_COLORS.primary} strokeWidth={2} dot={false} />
                <Line type="monotone" dataKey="path2" name="Path 2" stroke={CHART_COLORS.secondary} strokeWidth={2} dot={false} />
                <Line type="monotone" dataKey="path3" name="Path 3" stroke={CHART_COLORS.accent} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      )}

      {mode === "monty" && (
        <GlassCard
          title={`Monty Hall Win Rates (${trials.toLocaleString()} Simulated Games)`}
          subtitle="Switching doors doubles your probability of winning from 1/3 to 2/3"
          icon={Sparkles}
          accent="secondary"
        >
          <ChartFrame height={300}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <BarChart data={montyData} margin={{ top: 10, right: 20, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="strategy" tick={{ fill: CHART_COLORS.muted, fontSize: 12 }} />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v}%`} />} />
                <Bar dataKey="winRate" name="Win Rate" fill={CHART_COLORS.secondary} radius={[8, 8, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      )}
    </div>
  );
};
