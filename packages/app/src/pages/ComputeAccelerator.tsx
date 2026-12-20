import React, { useEffect, useMemo, useState } from "react";
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
} from "recharts";
import { Cpu, Zap, Play, Gauge, Activity } from "lucide-react";
import {
  checkWebGPUSupport,
  calculateDispatch,
  runGPUSimulation,
  selectOptimalBackend,
  DEFAULT_GPU_CROSSOVER_THRESHOLD,
  type SimulationResult as GPUSimResult,
} from "@quanteon/gpu";
import {
  GlassCard,
  StatTile,
  RangeControl,
  NeonButton,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";
import { MathTex } from "../components/MathTex";

export const ComputeAcceleratorPage: React.FC = () => {
  const [gpuSupported, setGpuSupported] = useState<boolean>(false);
  const [nPaths, setNPaths] = useState(10000);
  const [nSteps, setNSteps] = useState(50);
  const [volatility, setVolatility] = useState(0.22);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<GPUSimResult | null>(null);

  useEffect(() => {
    setGpuSupported(checkWebGPUSupport().supported);
  }, []);

  const runBench = async () => {
    setRunning(true);
    try {
      const res = await runGPUSimulation({
        nPaths,
        nSteps,
        dt: 1 / 252,
        initialValue: 100,
        drift: 0.06,
        volatility,
        model: "gbm",
        seed: Math.floor(Date.now() % 100000),
      });
      setResult(res);
    } finally {
      setRunning(false);
    }
  };

  useEffect(() => {
    runBench();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const dispatch = useMemo(() => calculateDispatch(nPaths, 64), [nPaths]);
  const workItems = nPaths * nSteps;
  const recommendedBackend = useMemo(
    () =>
      selectOptimalBackend(
        workItems,
        gpuSupported,
        true,
        DEFAULT_GPU_CROSSOVER_THRESHOLD,
      ),
    [workItems, gpuSupported],
  );
  const routerReason = !gpuSupported
    ? "no WebGPU adapter"
    : workItems >= DEFAULT_GPU_CROSSOVER_THRESHOLD
      ? `>= ${(DEFAULT_GPU_CROSSOVER_THRESHOLD / 1024).toFixed(0)}k items`
      : `< ${(DEFAULT_GPU_CROSSOVER_THRESHOLD / 1024).toFixed(0)}k items`;

  const histogramData = useMemo(() => {
    if (!result || result.terminalValues.length === 0) return [];
    const vals = Array.from(result.terminalValues).filter((v) => Number.isFinite(v));
    if (vals.length === 0) return [];
    const min = Math.min(...vals);
    const max = Math.max(...vals);
    const bins = 28;
    const width = (max - min) / bins || 1;
    const counts = new Array<number>(bins).fill(0);
    for (const v of vals) {
      const b = Math.min(bins - 1, Math.floor((v - min) / width));
      counts[b]!++;
    }
    return counts.map((count, i) => ({
      bucket: (min + (i + 0.5) * width).toFixed(1),
      count,
    }));
  }, [result]);

  const throughput =
    result && result.executionTimeMs > 0
      ? Math.round((nPaths / result.executionTimeMs) * 1000)
      : 0;

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            WebGPU & Parallel Compute Accelerator
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Powered by <code className="text-[var(--q-primary)]">@quanteon/gpu</code> —
            WGSL compute dispatch planner with automatic CPU fallback and live terminal distribution profiling.
          </p>
        </div>
        <NeonButton onClick={runBench} disabled={running}>
          <Play className="h-3.5 w-3.5" />
          {running ? "Executing Kernel..." : "Run Kernel Benchmark"}
        </NeonButton>
      </div>

      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Active Backend"
          value={result ? result.backend.toUpperCase() : gpuSupported ? "WEBGPU" : "CPU"}
          sublabel={`Router: ${recommendedBackend.toUpperCase()} (${routerReason})`}
          icon={Cpu}
          accent={gpuSupported ? "secondary" : "primary"}
        />
        <StatTile
          label="Execution Time"
          value={result ? `${result.executionTimeMs.toFixed(1)} ms` : "—"}
          sublabel={`${nPaths.toLocaleString()} paths × ${nSteps} steps`}
          icon={Zap}
          accent="accent"
        />
        <StatTile
          label="Throughput"
          value={throughput ? `${(throughput / 1000).toFixed(1)}k / s` : "—"}
          sublabel={`WGSL dispatch: [${dispatch.join(", ")}]`}
          icon={Gauge}
          accent="warning"
        />
        <StatTile
          label="Terminal Mean"
          value={result ? result.statistics.mean.toFixed(2) : "—"}
          sublabel={result ? `StdDev: ${result.statistics.stdDev.toFixed(2)}` : ""}
          icon={Activity}
          accent="secondary"
        />
      </div>

      <GlassCard title="Kernel Dispatch Configuration" icon={Cpu}>
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
          <RangeControl
            label="Simulated Paths"
            value={nPaths}
            min={1000}
            max={50000}
            step={1000}
            format={(v) => v.toLocaleString()}
            onChange={setNPaths}
          />
          <RangeControl
            label="Time Steps"
            value={nSteps}
            min={10}
            max={252}
            step={10}
            onChange={setNSteps}
          />
          <RangeControl
            label="Volatility (σ)"
            value={volatility * 100}
            min={5}
            max={60}
            step={1}
            format={(v) => `${v.toFixed(0)}%`}
            onChange={(v) => setVolatility(v / 100)}
          />
        </div>
      </GlassCard>

      <GlassCard
        title="Kernel Terminal Value Distribution"
        subtitle="Histogram built directly from Float32Array terminal path output buffer"
        icon={Activity}
        accent="primary"
      >
        <ChartFrame height={320}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <BarChart data={histogramData} margin={{ top: 10, right: 16, left: 0, bottom: 16 }}>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
              <XAxis dataKey="bucket" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
              <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <Tooltip content={<GlassTooltip labelPrefix={<><MathTex tex="S_T" /> ≈ </>} valueFormatter={(v) => `${v} paths`} />} />
              <Bar dataKey="count" name="Paths" fill={CHART_COLORS.primary} radius={[4, 4, 0, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>
    </div>
  );
};
