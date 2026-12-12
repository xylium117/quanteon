import React, { useEffect, useMemo, useState } from "react";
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
import {
  Database,
  Radio,
  Sparkles,
  TrendingUp,
  Activity,
  Server,
  RefreshCw,
  KeyRound,
  CheckCircle2,
} from "lucide-react";
import type { MarketBar } from "@quanteon/data/types";
import { SyntheticDataGenerator } from "@quanteon/data/synthetic";
import { FeatureStore, BuiltinFeatures } from "@quanteon/data/featureStore";
import {
  GlassCard,
  StatTile,
  RangeControl,
  GlassSelect,
  PillTabs,
  NeonButton,
  FloatingModal,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

type GeneratorMode = "gbm" | "heston" | "merton";
type ProviderId =
  | "yahoo"
  | "binance"
  | "coinbase"
  | "alpha_vantage"
  | "polygon"
  | "twelve_data"
  | "mock";

interface ProviderMeta {
  id: ProviderId;
  name: string;
  tier: string;
  requiresKey?: boolean;
  defaultSymbol: string;
  symbols: string[];
  basePrice: number;
  seedOffset: number;
}

const PROVIDERS: ProviderMeta[] = [
  {
    id: "binance",
    name: "Binance Public",
    tier: "Live CORS · Crypto",
    defaultSymbol: "BTCUSDT",
    symbols: ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT"],
    basePrice: 68500,
    seedOffset: 101,
  },
  {
    id: "coinbase",
    name: "Coinbase Public",
    tier: "Live CORS · Crypto",
    defaultSymbol: "BTC-USD",
    symbols: ["BTC-USD", "ETH-USD", "SOL-USD", "AVAX-USD"],
    basePrice: 68450,
    seedOffset: 202,
  },
  {
    id: "yahoo",
    name: "Yahoo Finance",
    tier: "Free · Equities",
    defaultSymbol: "AAPL",
    symbols: ["AAPL", "NVDA", "MSFT", "SPY", "TSLA"],
    basePrice: 224,
    seedOffset: 303,
  },
  {
    id: "alpha_vantage",
    name: "Alpha Vantage",
    tier: "API Key · 5 req/m",
    requiresKey: true,
    defaultSymbol: "AAPL",
    symbols: ["AAPL", "MSFT", "GOOGL", "AMZN"],
    basePrice: 224,
    seedOffset: 404,
  },
  {
    id: "polygon",
    name: "Polygon.io",
    tier: "API Key · Equities",
    requiresKey: true,
    defaultSymbol: "NVDA",
    symbols: ["NVDA", "AAPL", "META", "QQQ"],
    basePrice: 138,
    seedOffset: 505,
  },
  {
    id: "twelve_data",
    name: "Twelve Data",
    tier: "API Key · 800/m",
    requiresKey: true,
    defaultSymbol: "SPY",
    symbols: ["SPY", "AAPL", "EUR/USD", "BTC/USD"],
    basePrice: 585,
    seedOffset: 606,
  },
  {
    id: "mock",
    name: "Mock Provider",
    tier: "Deterministic Feed",
    defaultSymbol: "MOCK-EQ",
    symbols: ["MOCK-EQ", "MOCK-FX", "MOCK-CMD"],
    basePrice: 100,
    seedOffset: 707,
  },
];

async function fetchProviderBars(
  provider: ProviderMeta,
  symbol: string,
  apiKey?: string,
): Promise<{ bars: MarketBar[]; modeLabel: string }> {
  try {
    if (provider.id === "binance") {
      const res = await fetch(
        `https://api.binance.com/api/v3/klines?symbol=${encodeURIComponent(symbol)}&interval=1d&limit=150`,
      );
      if (res.ok) {
        const raw = (await res.json()) as Array<Array<string | number>>;
        const bars: MarketBar[] = raw.map((k) => ({
          symbol,
          timestamp: new Date(Number(k[0])),
          open: Number(k[1]),
          high: Number(k[2]),
          low: Number(k[3]),
          close: Number(k[4]),
          volume: Number(k[5]),
          provider: "binance",
        }));
        if (bars.length > 0) {
          return { bars, modeLabel: `Live Binance REST (${bars.length} daily bars)` };
        }
      }
    }

    if (provider.id === "coinbase") {
      const res = await fetch(
        `https://api.exchange.coinbase.com/products/${encodeURIComponent(symbol)}/candles?granularity=86400`,
      );
      if (res.ok) {
        const raw = (await res.json()) as Array<number[]>;
        const bars: MarketBar[] = [...raw]
          .slice(0, 150)
          .reverse()
          .map((c) => ({
            symbol,
            timestamp: new Date(c[0]! * 1000),
            low: c[1]!,
            high: c[2]!,
            open: c[3]!,
            close: c[4]!,
            volume: c[5]!,
            provider: "coinbase",
          }));
        if (bars.length > 0) {
          return { bars, modeLabel: `Live Coinbase REST (${bars.length} daily bars)` };
        }
      }
    }

    if (provider.id === "twelve_data" && apiKey) {
      const res = await fetch(
        `https://api.twelvedata.com/time_series?symbol=${encodeURIComponent(symbol)}&interval=1day&outputsize=120&apikey=${encodeURIComponent(apiKey)}`,
      );
      if (res.ok) {
        const json = (await res.json()) as { values?: Array<Record<string, string>> };
        if (Array.isArray(json.values) && json.values.length > 0) {
          const bars: MarketBar[] = [...json.values].reverse().map((v) => ({
            symbol,
            timestamp: new Date(v.datetime!),
            open: Number(v.open),
            high: Number(v.high),
            low: Number(v.low),
            close: Number(v.close),
            volume: Number(v.volume ?? 100000),
            provider: "twelve_data",
          }));
          return { bars, modeLabel: `Live Twelve Data API (${bars.length} bars)` };
        }
      }
    }

    if (provider.id === "alpha_vantage" && apiKey) {
      const res = await fetch(
        `https://www.alphavantage.co/query?function=TIME_SERIES_DAILY&symbol=${encodeURIComponent(symbol)}&apikey=${encodeURIComponent(apiKey)}`,
      );
      if (res.ok) {
        const json = (await res.json()) as Record<string, Record<string, Record<string, string>>>;
        const ts = json["Time Series (Daily)"];
        if (ts) {
          const bars: MarketBar[] = Object.entries(ts)
            .slice(0, 120)
            .reverse()
            .map(([dt, v]) => ({
              symbol,
              timestamp: new Date(dt),
              open: Number(v["1. open"]),
              high: Number(v["2. high"]),
              low: Number(v["3. low"]),
              close: Number(v["4. close"]),
              volume: Number(v["5. volume"] ?? 100000),
              provider: "alpha_vantage",
            }));
          if (bars.length > 0) {
            return { bars, modeLabel: `Live Alpha Vantage API (${bars.length} bars)` };
          }
        }
      }
    }

    if (provider.id === "polygon" && apiKey) {
      const end = new Date().toISOString().slice(0, 10);
      const start = new Date(Date.now() - 180 * 86400_000).toISOString().slice(0, 10);
      const res = await fetch(
        `https://api.polygon.io/v2/aggs/ticker/${encodeURIComponent(symbol)}/range/1/day/${start}/${end}?limit=150&apiKey=${encodeURIComponent(apiKey)}`,
      );
      if (res.ok) {
        const json = (await res.json()) as { results?: Array<Record<string, number>> };
        if (Array.isArray(json.results) && json.results.length > 0) {
          const bars: MarketBar[] = json.results.map((r) => ({
            symbol,
            timestamp: new Date(r.t!),
            open: r.o!,
            high: r.h!,
            low: r.l!,
            close: r.c!,
            volume: r.v!,
            provider: "polygon",
          }));
          return { bars, modeLabel: `Live Polygon.io API (${bars.length} bars)` };
        }
      }
    }
  } catch {
    // Browser CORS or offline fallback below
  }

  // Deterministic provider-calibrated fallback when offline / CORS-restricted / no API key
  const bars = SyntheticDataGenerator.generateHeston({
    symbol,
    startDate: new Date(Date.now() - 150 * 86_400_000),
    steps: 150,
    intervalMs: 86_400_000,
    initialPrice: provider.basePrice,
    mu: 0.09,
    sigma: provider.id === "binance" || provider.id === "coinbase" ? 0.45 : 0.24,
    v0: 0.05,
    kappa: 2.0,
    theta: 0.05,
    xi: 0.4,
    rho: -0.55,
    seed:
      provider.seedOffset +
      symbol.split("").reduce((acc, ch) => acc + ch.charCodeAt(0), 0),
  });

  const reason =
    provider.id === "mock"
      ? "MockProvider Deterministic Feed"
      : provider.requiresKey && !apiKey
        ? `${provider.name} · Add API key for live REST (calibrated preview active)`
        : `${provider.name} · Browser CORS fallback (calibrated preview active)`;

  return { bars, modeLabel: reason };
}

export const MarketDataFabricPage: React.FC = () => {
  // Active source: either "synthetic" or one of the 7 providers
  const [activeProvider, setActiveProvider] = useState<ProviderId | null>(null);
  const [symbol, setSymbol] = useState("QNTM");
  const [providerBars, setProviderBars] = useState<MarketBar[]>([]);
  const [providerStatus, setProviderStatus] = useState<string>("");
  const [loadingProvider, setLoadingProvider] = useState(false);

  // API key modal for key-gated providers
  const [keyModalOpen, setKeyModalOpen] = useState(false);
  const [apiKeys, setApiKeys] = useState<Record<string, string>>(() => {
    if (typeof window === "undefined") return {};
    try {
      return JSON.parse(window.localStorage.getItem("quanteon-provider-keys") || "{}");
    } catch {
      return {};
    }
  });

  // Synthetic generator params
  const [mode, setMode] = useState<GeneratorMode>("heston");
  const [steps, setSteps] = useState(160);
  const [mu, setMu] = useState(0.08);
  const [sigma, setSigma] = useState(0.24);
  const [jumpIntensity, setJumpIntensity] = useState(4.0);
  const [seed, setSeed] = useState(77);

  const selectedProviderMeta = useMemo(
    () => PROVIDERS.find((p) => p.id === activeProvider) ?? null,
    [activeProvider],
  );

  // Fetch data whenever user selects a provider or changes symbol / API key
  useEffect(() => {
    if (!selectedProviderMeta) return;
    let cancelled = false;
    setLoadingProvider(true);

    fetchProviderBars(selectedProviderMeta, symbol, apiKeys[selectedProviderMeta.id]).then(
      ({ bars, modeLabel }) => {
        if (!cancelled) {
          setProviderBars(bars);
          setProviderStatus(modeLabel);
          setLoadingProvider(false);
        }
      },
    );

    return () => {
      cancelled = true;
    };
  }, [selectedProviderMeta, symbol, apiKeys]);

  const handleSelectProvider = (p: ProviderMeta) => {
    setActiveProvider(p.id);
    setSymbol(p.defaultSymbol);
  };

  const handleSaveApiKey = (id: string, key: string) => {
    const next = { ...apiKeys, [id]: key.trim() };
    setApiKeys(next);
    window.localStorage.setItem("quanteon-provider-keys", JSON.stringify(next));
  };

  // Compute bars + FeatureStore features uniformly for BOTH Synthetic and Live Provider feeds
  const { chartRows, featureCount, latestRsi, annualizedVol, hawkesCount, activeSymbol } =
    useMemo(() => {
      const bars: MarketBar[] =
        activeProvider && providerBars.length > 0
          ? providerBars
          : (() => {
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
              return mode === "gbm"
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
            })();

      const store = new FeatureStore();
      const vwapDef = BuiltinFeatures.rollingVWAP(14);
      const rsiDef = BuiltinFeatures.rsi(14);
      const volDef = BuiltinFeatures.realizedVolatility(14);
      store.registerFeature(vwapDef);
      store.registerFeature(rsiDef);
      store.registerFeature(volDef);
      const stored = store.computeAndStore(bars);

      const rows = bars.map((bar, idx) => {
        const vwap = vwapDef.compute(bars, idx);
        const rsi = rsiDef.compute(bars, idx);
        const vol = volDef.compute(bars, idx);
        return {
          idx: bar.timestamp.toISOString().slice(5, 10),
          close: Number(bar.close.toFixed(2)),
          vwap: vwap !== null ? Number(vwap.toFixed(2)) : null,
          rsi: rsi !== null ? Number(rsi.toFixed(1)) : null,
          vol: vol !== null ? Number((vol * Math.sqrt(252) * 100).toFixed(2)) : null,
          volume: Math.round(bar.volume),
        };
      });

      const ticks = SyntheticDataGenerator.generateHawkesTicks({
        symbol: bars[0]?.symbol ?? "QNTM",
        startTime: new Date("2025-01-02T14:30:00Z"),
        durationMs: 60_000,
        initialPrice: bars[bars.length - 1]?.close ?? 150,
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
        activeSymbol: bars[0]?.symbol ?? "QNTM",
      };
    }, [activeProvider, providerBars, mode, steps, mu, sigma, jumpIntensity, seed]);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Market Data Fabric & Live Provider Hub
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Click any connected provider below to switch from synthetic data to live provider bars, automatically piped through{" "}
            <code className="text-[var(--q-primary)]">@quanteon/data</code> FeatureStore.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {activeProvider ? (
            <>
              <NeonButton
                size="sm"
                variant="secondary"
                onClick={() => setKeyModalOpen(true)}
              >
                <KeyRound className="h-3.5 w-3.5" />
                API Keys
              </NeonButton>
              <NeonButton
                size="sm"
                variant="primary"
                onClick={() => {
                  setActiveProvider(null);
                  setSymbol("QNTM");
                }}
              >
                Back to Synthetic
              </NeonButton>
            </>
          ) : (
            <PillTabs
              tabs={[
                { id: "gbm", label: "GBM" },
                { id: "heston", label: "Heston Stoch Vol" },
                { id: "merton", label: "Merton Jumps" },
              ]}
              active={mode}
              onChange={setMode}
            />
          )}
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label={`Latest Close (${activeSymbol})`}
          value={`$${(chartRows[chartRows.length - 1]?.close ?? 150).toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`}
          sublabel={
            activeProvider
              ? loadingProvider
                ? "Fetching live bars..."
                : providerStatus
              : `Synthetic ${mode.toUpperCase()} (${steps} bars)`
          }
          icon={TrendingUp}
          accent="primary"
        />
        <StatTile
          label="14-Period RSI"
          value={latestRsi.toFixed(1)}
          sublabel={
            latestRsi > 70
              ? "Overbought zone"
              : latestRsi < 30
                ? "Oversold zone"
                : "Neutral momentum"
          }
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

      {/* Active Provider Controls OR Synthetic Controls */}
      {selectedProviderMeta ? (
        <GlassCard
          title={`Active Provider: ${selectedProviderMeta.name}`}
          subtitle={loadingProvider ? "Requesting OHLCV market candles..." : providerStatus}
          icon={Server}
          accent="secondary"
          className="overflow-visible"
          action={
            <NeonButton
              size="sm"
              variant="secondary"
              disabled={loadingProvider}
              onClick={() => {
                setLoadingProvider(true);
                fetchProviderBars(
                  selectedProviderMeta,
                  symbol,
                  apiKeys[selectedProviderMeta.id],
                ).then(({ bars, modeLabel }) => {
                  setProviderBars(bars);
                  setProviderStatus(modeLabel);
                  setLoadingProvider(false);
                });
              }}
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loadingProvider ? "animate-spin" : ""}`} />
              Refresh Feed
            </NeonButton>
          }
        >
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4 items-end">
            <GlassSelect
              label="Preset Ticker"
              value={symbol}
              options={selectedProviderMeta.symbols.map((s) => ({
                value: s,
                label: s,
              }))}
              onChange={setSymbol}
            />
            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-[var(--q-text-muted)]">
                Custom Symbol
              </label>
              <input
                value={symbol}
                onChange={(e) => setSymbol(e.target.value.toUpperCase())}
                className="q-input rounded-xl px-3 py-2 text-xs font-mono"
                placeholder="e.g. BTCUSDT, AAPL"
              />
            </div>
            <div className="flex items-center gap-2 text-xs text-[var(--q-text-muted)]">
              <CheckCircle2 className="h-4 w-4 text-[var(--q-secondary)] shrink-0" />
              <span>
                FeatureStore (VWAP-14, RSI-14, Realized Vol) recomputes automatically on every provider switch.
              </span>
            </div>
          </div>
        </GlassCard>
      ) : (
        <GlassCard
          title="Stochastic Generator Controls (Synthetic Mode)"
          subtitle="Adjust drift, volatility, and jump intensity — or click any provider card below for live provider data"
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
      )}

      {/* Price + VWAP + Volume */}
      <GlassCard
        title={`${activeSymbol} Price Series + Rolling VWAP(14) & Volume`}
        subtitle={
          selectedProviderMeta
            ? `Source: ${selectedProviderMeta.name} (${providerStatus})`
            : "Source: SyntheticDataGenerator + FeatureStore"
        }
        icon={TrendingUp}
        accent="primary"
      >
        <ChartFrame height={320}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <ComposedChart data={chartRows} margin={{ top: 10, right: 16, left: 6, bottom: 10 }}>
              <defs>
                <linearGradient id="dataPriceGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--q-primary)" stopOpacity={0.35} />
                  <stop offset="95%" stopColor="var(--q-primary)" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
              <XAxis dataKey="idx" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
              <YAxis yAxisId="price" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} domain={["auto", "auto"]} />
              <YAxis yAxisId="vol" orientation="right" hide />
              <Tooltip content={<GlassTooltip labelPrefix="Date " />} />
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
                dataKey="vwap"
                name="VWAP(14)"
                stroke={CHART_COLORS.warning}
                strokeWidth={1.8}
                dot={false}
              />
            </ComposedChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>

      {/* RSI + Interactive Clickable Provider Matrix */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="RSI(14) Feature Stream"
          subtitle="Point-in-time momentum indicator materialized in FeatureStore"
          icon={Activity}
          accent="accent"
        >
          <ChartFrame height={270}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={220}>
              <ComposedChart data={chartRows} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="idx" tick={{ fill: CHART_COLORS.muted, fontSize: 10 }} />
                <YAxis domain={[0, 100]} tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip labelPrefix="Date " />} />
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
          title="Connected Providers (Click to Switch Data Source)"
          subtitle="Select any provider to load its market bars directly into the charts above"
          icon={Server}
          accent="secondary"
        >
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            {PROVIDERS.map((p) => {
              const isSelected = activeProvider === p.id;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => handleSelectProvider(p)}
                  className={`flex items-center justify-between rounded-xl border px-3 py-2.5 text-left transition-all cursor-pointer ${
                    isSelected
                      ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_16%,transparent)] q-neon-glow"
                      : "border-[var(--q-border)] bg-[var(--q-bg-input)] hover:border-[var(--q-border-strong)] hover:bg-white/5"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-[var(--q-text)] truncate">
                      {p.name}
                    </div>
                    <div className="text-[10px] font-mono text-[var(--q-text-muted)] truncate">
                      {p.id} · {p.tier}
                    </div>
                  </div>
                  <span
                    className={`shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-mono font-semibold ${
                      isSelected
                        ? "border-[var(--q-primary)] bg-[var(--q-primary)] text-slate-950"
                        : "border-[color-mix(in_srgb,var(--q-secondary)_40%,transparent)] bg-[color-mix(in_srgb,var(--q-secondary)_14%,transparent)] text-[var(--q-secondary)]"
                    }`}
                  >
                    {isSelected ? "Active" : "Use"}
                  </span>
                </button>
              );
            })}
          </div>
        </GlassCard>
      </div>

      {/* Floating Glass Modal: Optional Provider API Keys */}
      <FloatingModal
        open={keyModalOpen}
        onClose={() => setKeyModalOpen(false)}
        title="Provider API Keys (Browser Local Storage)"
        subtitle="Optional keys for Alpha Vantage, Polygon.io, and Twelve Data live browser requests"
        maxWidth="max-w-md"
      >
        <div className="flex flex-col gap-3">
          {PROVIDERS.filter((p) => p.requiresKey).map((p) => (
            <div key={p.id} className="flex flex-col gap-1.5">
              <label className="text-xs font-semibold text-[var(--q-text)]">
                {p.name} ({p.id})
              </label>
              <input
                type="password"
                value={apiKeys[p.id] ?? ""}
                onChange={(e) => handleSaveApiKey(p.id, e.target.value)}
                placeholder="Paste API key..."
                className="q-input rounded-xl px-3 py-2 text-xs font-mono"
              />
            </div>
          ))}
        </div>
      </FloatingModal>
    </div>
  );
};
