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
  ReferenceLine,
} from "recharts";
import { Database, Radio, Sparkles, TrendingUp, Activity, Server } from "lucide-react";
import { SyntheticDataGenerator } from "@quanteon/data/synthetic";
import { FeatureStore, BuiltinFeatures } from "@quanteon/data/featureStore";
import {
  GlassCard,
  StatTile,
  RangeControl,
  PillTabs,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

type GeneratorMode = "gbm" | "heston" | "merton";

const PROVIDERS = [
  { name: "Yahoo Finance", id: "yahoo", tier: "Free · No Key", status: "Ready" },
  { name: "Binance Public", id: "binance", tier: "Free · Crypto", status: "Ready" },
  { name: "Coinbase Public", id: "coinbase", tier: "Free · Crypto", status: "Ready" },
  { name: "Alpha Vantage", id: "alpha_vantage", tier: "API Key (.env)", status: "Configured" },
  { name: "Polygon.io", id: "polygon", tier: "API Key (.env)", status: "Configured" },
  { name: "Twelve Data", id: "twelve_data", tier: "800 req/min", status: "Configured" },
  { name: "Mock Provider", id: "mock", tier: "Deterministic", status: "Active" },
];

export const MarketDataFabricPage: React.FC = () => {
  const [mode, setMode] = useState<GeneratorMode>("heston");
  const [steps, setSteps] = useState(160);
  const [mu, setMu] = useState(0.08);
  const [sigma, setSigma] = useState(0.24);
  const [jumpIntensity, setJumpIntensity] = useState(4.0);
  const [seed, setSeed] = useState(77);

  const { chartRows, featureCount, latestRsi, annualizedVol, hawkesCount } = useMemo(() => {
    const base = {
      symbol: "QNTM",
      startDate: new Date("2025-01-02T14:30:00Z"),
      steps,
      intervalMs: 86_400_000,
      initialPrice: 150,
      mu,
      sigma,
      seed,
    };

    const bars =
      mode === "gbm"
        ? SyntheticDataGenerator.generateGBM(base)
        : mode === "heston"
          ? SyntheticDataGenerator.generateHeston({
              ...base,
              v0: sigma * sigma,
              kappa: 2.2,
              theta: sigma * sigma,
              xi: 0.45,
              rho: -0.65,
            })
          : SyntheticDataGenerator.generateMertonJumpDiffusion({
              ...base,
              jumpIntensity,
              jumpMean: -0.02,
              jumpStd: 0.05,
            });

    const store = new FeatureStore();
    const vwapDef = BuiltinFeatures.rollingVWAP(14);
    const rsiDef = BuiltinFeatures.rsi(14);
    const volDef = BuiltinFeatures.realizedVolatility(14);
    store.registerFeature(vwapDef);
    store.registerFeature(rsiDef);
    store.registerFeature(volDef);
    const stored = store.computeAndStore(bars);

    const rows = bars.map((bar, idx) => {
      const sma = vwapDef.compute(bars, idx);
      const rsi = rsiDef.compute(bars, idx);
      const vol = volDef.compute(bars, idx);
      return {
        idx: idx + 1,
        close: Number(bar.close.toFixed(2)),
        sma: sma !== null ? Number(sma.toFixed(2)) : null,
        rsi: rsi !== null ? Number(rsi.toFixed(1)) : null,
        vol: vol !== null ? Number((vol * Math.sqrt(252) * 100).toFixed(2)) : null,
        volume: Math.round(bar.volume),
      };
    });

    const ticks = SyntheticDataGenerator.generateHawkesTicks({
      symbol: "QNTM",
      startTime: new Date("2025-01-02T14:30:00Z"),
      durationMs: 60_000,
      initialPrice: 150,
      mu: 0.8,
      alpha: 0.4,
      beta: 1.5,
      tickSize: 0.01,
      seed,
    });

    const lastRow = rows[rows.length - 1];
    return {
      chartRows: rows,
      featureCount: stored,
      latestRsi: lastRow?.rsi ?? 50,
      annualizedVol: lastRow?.vol ?? sigma * 100,
      hawkesCount: ticks.length,
    };
  }, [mode, steps, mu, sigma, jumpIntensity, seed]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Market Data Fabric & Synthetic Lab
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Powered by <code className="text-[var(--q-primary)]">@quanteon/data</code> —
            GBM / Heston / Merton Jump-Diffusion generators, Hawkes ticks, Point-in-Time Feature Store, and 7 providers.
          </p>
        </div>
        <PillTabs
          tabs={[
            { id: "gbm", label: "GBM" },
            { id: "heston", label: "Heston Stoch Vol" },
            { id: "merton", label: "Merton Jumps" },
          ]}
          active={mode}
          onChange={setMode}
        />
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Latest Price (QNTM)"
          value={`$${chartRows[chartRows.length - 1]?.close.toFixed(2) ?? "150.00"}`}
          sublabel={`${steps} OHLCV bars generated`}
          icon={TrendingUp}
          accent="primary"
        />
        <StatTile
          label="14-Period RSI"
          value={latestRsi.toFixed(1)}
          sublabel={latestRsi > 70 ? "Overbought zone" : latestRsi < 30 ? "Oversold zone" : "Neutral momentum"}
          icon={Activity}
          accent="accent"
        />
        <StatTile
          label="Realized Vol (Ann.)"
          value={`${annualizedVol.toFixed(1)}%`}
          sublabel="FeatureStore point-in-time"
          icon={Sparkles}
          accent="warning"
        />
        <StatTile
          label="Feature Records"
          value={featureCount.toLocaleString()}
          sublabel={`Hawkes 60s arrivals: ${hawkesCount} ticks`}
          icon={Database}
          accent="secondary"
        />
      </div>

      {/* Parameters */}
      <GlassCard
        title="Stochastic Generator Controls"
        subtitle="Adjust drift, volatility, jump intensity, and seed to regenerate OHLCV bars and technical features live"
        icon={Radio}
        action={
          <button
            type="button"
            onClick={() => setSeed((s) => s + 11)}
            className="q-glass rounded-xl px-3 py-1.5 text-xs font-semibold text-[var(--q-primary)] hover:border-[var(--q-primary)] cursor-pointer"
          >
            New Seed ({seed})
          </button>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <RangeControl
            label="Horizon Bars"
            value={steps}
            min={60}
            max={300}
            step={20}
            format={(v) => `${v} bars`}
            onChange={setSteps}
          />
          <RangeControl
            label="Annual Drift (μ)"
            value={mu * 100}
            min={-20}
            max={30}
            step={1}
            format={(v) => `${v.toFixed(0)}%`}
            onChange={(v) => setMu(v / 100)}
          />
          <RangeControl
            label="Volatility (σ)"
            value={sigma * 100}
            min={5}
            max={65}
            step={1}
            format={(v) => `${v.toFixed(0)}%`}
            onChange={(v) => setSigma(v / 100)}
          />
          <RangeControl
            label="Jump Intensity (λ)"
            value={jumpIntensity}
            min={0.5}
            max={12}
            step={0.5}
            format={(v) => `${v.toFixed(1)}/yr`}
            onChange={setJumpIntensity}
          />
        </div>
      </GlassCard>

      {/* Price + SMA + Volume */}
      <GlassCard
        title="Synthetic Price Series + 14-Period SMA & Volume"
        subtitle="Computed via SyntheticDataGenerator and FeatureStore"
        icon={TrendingUp}
        accent="primary"
      >
        <ChartFrame height={320}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <ComposedChart data={chartRows} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
              <defs>
                <linearGradient id="dataPriceGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--q-primary)" stopOpacity={0.35} />
                  <stop offset="95%" stopColor="var(--q-primary)" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
              <XAxis dataKey="idx" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <YAxis yAxisId="price" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} domain={["auto", "auto"]} />
              <YAxis yAxisId="vol" orientation="right" hide />
              <Tooltip content={<GlassTooltip labelPrefix="Bar #" />} />
              <Bar yAxisId="vol" dataKey="volume" name="Volume" fill="rgba(148,163,184,0.16)" />
              <Area
                yAxisId="price"
                type="monotone"
                dataKey="close"
                name="Close Price"
                stroke={CHART_COLORS.primary}
                strokeWidth={2.2}
                fill="url(#dataPriceGrad)"
              />
              <Line
                yAxisId="price"
                type="monotone"
                dataKey="sma"
                name="SMA(14)"
                stroke={CHART_COLORS.warning}
                strokeWidth={1.8}
                dot={false}
              />
            </ComposedChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>

      {/* RSI + Provider Matrix */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="RSI(14) & Realized Volatility Feature Stream"
          subtitle="Point-in-time features materialized in FeatureStore"
          icon={Activity}
          accent="accent"
        >
          <ChartFrame height={260}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <ComposedChart data={chartRows} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="idx" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="Bar #" />} />
                <ReferenceLine y={70} stroke={CHART_COLORS.danger} strokeDasharray="4 4" />
                <ReferenceLine y={30} stroke={CHART_COLORS.secondary} strokeDasharray="4 4" />
                <Line
                  type="monotone"
                  dataKey="rsi"
                  name="RSI(14)"
                  stroke={CHART_COLORS.accent}
                  strokeWidth={2}
                  dot={false}
                />
              </ComposedChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="Connected Providers & Storage Fabric"
          subtitle="7 data providers + 3 storage backends (Memory, Parquet, DuckDB) in @quanteon/data"
          icon={Server}
          accent="secondary"
        >
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            {PROVIDERS.map((p) => (
              <div
                key={p.id}
                className="flex items-center justify-between rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-2.5"
              >
                <div>
                  <div className="text-xs font-semibold text-[var(--q-text)]">{p.name}</div>
                  <div className="text-[10px] font-mono text-[var(--q-text-muted)]">
                    {p.id} · {p.tier}
                  </div>
                </div>
                <span className="rounded-full border border-[color-mix(in_srgb,var(--q-secondary)_40%,transparent)] bg-[color-mix(in_srgb,var(--q-secondary)_14%,transparent)] px-2 py-0.5 text-[10px] font-mono font-semibold text-[var(--q-secondary)]">
                  {p.status}
                </span>
              </div>
            ))}
          </div>
        </GlassCard>
      </div>
    </div>
  );
};
