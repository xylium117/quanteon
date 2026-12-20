import React, { useEffect, useState } from "react";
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
  Legend,
} from "recharts";
import {
  Layers,
  RotateCcw,
  Sparkles,
  TrendingUp,
  BarChart3,
  Cpu,
  Zap,
} from "lucide-react";
import { checkWebGPUSupport, getGPUExecutor } from "@quanteon/gpu";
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
import { MathTex } from "../components/MathTex";

type LabMode = "lln" | "clt" | "walk" | "monty";

const WEBGPU_THRESHOLD = 50_000;

function generateFastCPU(count: number, seed: number): Float32Array {
  const out = new Float32Array(count);
  let state = (seed >>> 0) || 1;
  for (let i = 0; i < count; i++) {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    out[i] = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  return out;
}

interface LabComputation {
  backend: "webgpu" | "cpu";
  elapsedMs: number;
  samplesGenerated: number;
  llnData: { n: number; mean: number }[];
  cltData: { bucket: string; count: number }[];
  walkData: { step: number; path1: number; path2: number; path3: number }[];
  montyData: { strategy: string; theoretical: number; actual: number }[];
}

export const ProbabilityLabPage: React.FC = () => {
  const [mode, setMode] = useState<LabMode>("lln");
  const [trials, setTrials] = useState(25000);
  const [sampleN, setSampleN] = useState(12);
  const [seed, setSeed] = useState(42);
  const [comp, setComp] = useState<LabComputation | null>(null);

  useEffect(() => {
    let cancelled = false;

    const runAutoCompute = async () => {
      const t0 = performance.now();

      const needed =
        mode === "clt"
          ? trials * sampleN
          : mode === "walk"
            ? Math.min(500, trials) * 3
            : mode === "monty"
              ? trials * 2
              : trials;

      // Auto-select whichever is faster: synchronous typed-array CPU for small/medium
      // batches or non-WebGPU devices, WebGPU compute shaders for large batches.
      let u: Float32Array;
      let backend: "webgpu" | "cpu" = "cpu";
      if (checkWebGPUSupport().supported && needed >= WEBGPU_THRESHOLD) {
        const executor = getGPUExecutor({ preferGPU: true });
        await executor.initialize();
        backend = executor.getBackend();
        u =
          backend === "webgpu"
            ? await executor.generateRNG(needed, seed)
            : generateFastCPU(needed, seed);
      } else {
        u = generateFastCPU(needed, seed);
      }

      const llnData: { n: number; mean: number }[] = [];
      const cltData: { bucket: string; count: number }[] = [];
      const walkData: { step: number; path1: number; path2: number; path3: number }[] = [];
      const montyData: { strategy: string; theoretical: number; actual: number }[] = [];

      if (mode === "lln") {
        let sum = 0;
        const stride = Math.max(1, Math.floor(trials / 120));
        for (let i = 0; i < trials; i++) {
          sum += (u[i] ?? 0) < 0.5 ? 1 : 0;
          const n = i + 1;
          if (n % stride === 0 || n === trials) {
            llnData.push({ n, mean: Number((sum / n).toFixed(5)) });
          }
        }
      } else if (mode === "clt") {
        const bins = 28;
        const counts = new Uint32Array(bins);
        for (let t = 0; t < trials; t++) {
          let s = 0;
          const offset = t * sampleN;
          for (let k = 0; k < sampleN; k++) s += u[offset + k] ?? 0;
          const mean = s / sampleN;
          const b = Math.min(bins - 1, Math.floor(mean * bins));
          counts[b]!++;
        }
        for (let i = 0; i < bins; i++) {
          cltData.push({
            bucket: ((i + 0.5) / bins).toFixed(2),
            count: counts[i]!,
          });
        }
      } else if (mode === "walk") {
        const steps = Math.min(500, trials);
        let p1 = 0;
        let p2 = 0;
        let p3 = 0;
        for (let i = 0; i < steps; i++) {
          p1 += (u[i * 3] ?? 0) < 0.5 ? 1 : -1;
          p2 += (u[i * 3 + 1] ?? 0) < 0.5 ? 1 : -1;
          p3 += (u[i * 3 + 2] ?? 0) < 0.5 ? 1 : -1;
          walkData.push({ step: i + 1, path1: p1, path2: p2, path3: p3 });
        }
      } else if (mode === "monty") {
        let stayWins = 0;
        let switchWins = 0;
        for (let i = 0; i < trials; i++) {
          const car = Math.floor((u[i * 2] ?? 0) * 3);
          const pick = Math.floor((u[i * 2 + 1] ?? 0) * 3);
          if (pick === car) stayWins++;
          else switchWins++;
        }
        montyData.push(
          {
            strategy: "Stay",
            theoretical: 33.33,
            actual: Number(((stayWins / trials) * 100).toFixed(2)),
          },
          {
            strategy: "Switch",
            theoretical: 66.67,
            actual: Number(((switchWins / trials) * 100).toFixed(2)),
          },
        );
      }

      const elapsedMs = performance.now() - t0;
      if (!cancelled) {
        setComp({
          backend,
          elapsedMs,
          samplesGenerated: needed,
          llnData,
          cltData,
          walkData,
          montyData,
        });
      }
    };

    runAutoCompute();
    return () => {
      cancelled = true;
    };
  }, [mode, trials, sampleN, seed]);

  const throughput =
    comp && comp.elapsedMs > 0
      ? Math.round((comp.samplesGenerated / comp.elapsedMs) * 1000)
      : 0;

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Probability Laboratory
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Interactive stochastic theorems with automatic CPU / WebGPU compute dispatch for lowest latency.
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
          <NeonButton variant="secondary" size="sm" onClick={() => setSeed((s) => s + 19)}>
            <RotateCcw className="h-3.5 w-3.5" />
            Reseed
          </NeonButton>
        </div>
      </div>

      {/* Compute Telemetry Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Active Engine"
          value={comp?.backend === "webgpu" ? "Auto · WebGPU" : "Auto · CPU"}
          sublabel={
            comp?.backend === "webgpu"
              ? "Parallel shader batch (large workload)"
              : "Synchronous typed-array fast path"
          }
          icon={Cpu}
          accent={comp?.backend === "webgpu" ? "secondary" : "primary"}
        />
        <StatTile
          label="Compute Time"
          value={comp ? `${comp.elapsedMs.toFixed(1)} ms` : "—"}
          sublabel={`${(comp?.samplesGenerated ?? 0).toLocaleString()} variates generated`}
          icon={Zap}
          accent="warning"
        />
        <StatTile
          label="Throughput"
          value={throughput ? `${(throughput / 1_000_000).toFixed(2)}M / s` : "—"}
          sublabel="Random draws per second"
          icon={Sparkles}
          accent="accent"
        />
        <StatTile
          label={mode === "lln" ? "Final Proportion" : "Active Trials"}
          value={
            mode === "lln"
              ? (comp?.llnData[comp.llnData.length - 1]?.mean.toFixed(4) ?? "0.5000")
              : trials.toLocaleString()
          }
          sublabel={mode === "lln" ? "Theory: 0.5000" : `Seed: ${seed}`}
          icon={TrendingUp}
          accent="secondary"
        />
      </div>

      <GlassCard title="Experiment Parameters" icon={Layers}>
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-5">
          <RangeControl
            label="Number of Trials"
            value={trials}
            min={500}
            max={200000}
            step={500}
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
        <GlassCard
          title={`Law of Large Numbers Convergence (${trials.toLocaleString()} Trials)`}
          icon={TrendingUp}
        >
          <ChartFrame height={340}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <LineChart data={comp?.llnData ?? []} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="n" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis domain={[0.35, 0.65]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="Trial #" />} />
                <ReferenceLine y={0.5} stroke={CHART_COLORS.secondary} strokeDasharray="4 4" />
                <Line
                  type="monotone"
                  dataKey="mean"
                  name="Running Mean"
                  stroke={CHART_COLORS.primary}
                  strokeWidth={2.2}
                  dot={false}
                />
              </LineChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      )}

      {mode === "clt" && (
        <GlassCard
          title={`Central Limit Theorem (${trials.toLocaleString()} Means, n = ${sampleN})`}
          subtitle="Even uniform variables converge rapidly to a Gaussian bell curve as n increases"
          icon={BarChart3}
          accent="accent"
        >
          <ChartFrame height={340}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <BarChart data={comp?.cltData ?? []} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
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
          subtitle={<>Brownian scaling: <MathTex tex="\mathbb{E}[|S_t|] \propto \sqrt{t}" /></>}
          icon={TrendingUp}
          accent="primary"
        >
          <ChartFrame height={340}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <LineChart data={comp?.walkData ?? []} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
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
          subtitle="Simulated win rates overlaid directly over theoretical expectations (33.33% Stay vs 66.67% Switch)"
          icon={Sparkles}
          accent="secondary"
        >
          <ChartFrame height={310}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <BarChart
                data={comp?.montyData ?? []}
                margin={{ top: 10, right: 20, left: 0, bottom: 10 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis
                  xAxisId="bg"
                  dataKey="strategy"
                  tick={{ fill: CHART_COLORS.muted, fontSize: 12 }}
                />
                <XAxis xAxisId="fg" dataKey="strategy" hide />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} tickFormatter={(v) => `${v}%`} />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v}%`} />} />
                <Legend wrapperStyle={{ fontSize: "12px", color: "var(--q-text-muted)" }} />
                <Bar
                  xAxisId="bg"
                  dataKey="theoretical"
                  name="Theoretical Expectation"
                  fill="rgba(148, 163, 184, 0.24)"
                  stroke="rgba(148, 163, 184, 0.6)"
                  strokeWidth={1.5}
                  barSize={84}
                  radius={[10, 10, 0, 0]}
                />
                <Bar
                  xAxisId="fg"
                  dataKey="actual"
                  name="Simulated (Actual)"
                  fill={CHART_COLORS.secondary}
                  fillOpacity={0.9}
                  barSize={56}
                  radius={[8, 8, 0, 0]}
                />
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      )}
    </div>
  );
};
