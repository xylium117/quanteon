import React, { useMemo, useState } from "react";
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Cell,
} from "recharts";
import {
  Briefcase,
  TrendingUp,
  Shield,
  Sliders,
  Layers,
  Activity,
} from "lucide-react";
import {
  RiskPremiaOptimizer,
  runRiskPremiaBacktest,
  estimateFactorModelFromReturns,
  DEFAULT_TRANSACTION_COSTS,
  type RiskPremiaStrategy,
  type RiskPremiaConfig,
} from "@quanteon/core";
import {
  GlassCard,
  StatTile,
  RangeControl,
  ChartFrame,
  GlassTooltip,
  CHART_COLORS,
} from "../components/GlassPrimitives";

const ASSETS = [
  "US Equities",
  "Tech Growth",
  "Intl Developed",
  "US Treasuries",
  "Corp Credit",
  "Gold",
  "Commodities",
  "Crypto Beta",
];

const FACTORS = ["Market", "Momentum", "Value", "Quality", "Low-Vol"];

const STRATEGIES: { id: RiskPremiaStrategy; label: string; desc: string }[] = [
  { id: "risk-parity", label: "Risk Parity", desc: "Inverse-volatility balanced risk" },
  { id: "equal-risk-contribution", label: "ERC", desc: "Equal marginal risk contribution" },
  { id: "minimum-variance", label: "Min Variance", desc: "Global minimum variance portfolio" },
  { id: "maximum-diversification", label: "Max Div", desc: "Maximize diversification ratio" },
  { id: "multi-factor", label: "Multi-Factor", desc: "Balanced factor risk premia tilt" },
  { id: "factor-momentum", label: "Momentum", desc: "Cross-sectional trend factor tilt" },
  { id: "factor-value", label: "Value", desc: "Mean-reversion valuation tilt" },
  { id: "factor-low-vol", label: "Low Vol", desc: "Defensive volatility compression" },
];

function generateSyntheticReturns(seed: number, periods = 180) {
  let s = seed >>> 0;
  const rand = () => {
    let t = (s += 0x6d2b79f5);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const gauss = () =>
    Math.sqrt(-2 * Math.log(Math.max(1e-9, rand()))) *
    Math.cos(2 * Math.PI * rand());

  const factorDrifts = [0.00045, 0.00032, 0.00022, 0.00028, 0.00018];
  const factorVols = [0.011, 0.008, 0.007, 0.006, 0.005];
  const betas = [
    [1.0, 0.25, 0.1, 0.2, -0.1],
    [1.25, 0.75, -0.35, 0.35, -0.4],
    [0.9, 0.15, 0.35, 0.1, -0.05],
    [-0.2, -0.1, 0.05, 0.4, 0.7],
    [0.35, 0.05, 0.25, 0.35, 0.35],
    [0.05, 0.3, 0.1, 0.15, 0.45],
    [0.45, 0.4, 0.2, -0.1, -0.15],
    [1.45, 0.9, -0.25, -0.3, -0.75],
  ];

  const factorSeries: number[][] = [];
  const assetSeries: number[][] = [];

  for (let t = 0; t < periods; t++) {
    const f = factorDrifts.map((d, j) => d + factorVols[j]! * gauss());
    factorSeries.push(f);
    const a = betas.map((b) => {
      let r = 0;
      for (let j = 0; j < f.length; j++) r += b[j]! * f[j]!;
      return r + 0.004 * gauss();
    });
    assetSeries.push(a);
  }
  return { assetSeries, factorSeries };
}

export const PortfolioOptimizerPage: React.FC = () => {
  const [strategy, setStrategy] = useState<RiskPremiaStrategy>("risk-parity");
  const [riskAversion, setRiskAversion] = useState(2.5);
  const [costBps, setCostBps] = useState(8);
  const [rebalFreq, setRebalFreq] = useState(20);
  const [maxWeight, setMaxWeight] = useState(0.45);
  const [seed, setSeed] = useState(42);

  const { optResult, backtest } = useMemo(() => {
    const { assetSeries, factorSeries } = generateSyntheticReturns(seed, 200);
    const factorModel = estimateFactorModelFromReturns(
      assetSeries.slice(0, 80),
      factorSeries.slice(0, 80),
      FACTORS,
    );

    const config: RiskPremiaConfig = {
      strategy,
      factorModel,
      targetExposures: [0.8, 0.4, 0.3, 0.3, 0.2],
      riskAversion,
      transactionCosts: {
        ...DEFAULT_TRANSACTION_COSTS,
        type: "linear",
        linearCostBps: costBps,
      },
      constraints: {
        longOnly: true,
        minWeight: 0,
        maxWeight,
      },
      rebalanceFrequency: rebalFreq,
      estimationWindow: 60,
    };

    const optimizer = new RiskPremiaOptimizer();
    const opt = optimizer.optimize(config, undefined, [], ASSETS);
    const bt = runRiskPremiaBacktest(
      config,
      assetSeries,
      factorSeries,
      undefined,
      ASSETS,
    );
    return { optResult: opt, backtest: bt };
  }, [strategy, riskAversion, costBps, rebalFreq, maxWeight, seed]);

  const weightChartData = useMemo(
    () =>
      ASSETS.map((name, idx) => ({
        name,
        weight: Number(((optResult.weights[idx] ?? 0) * 100).toFixed(2)),
      })),
    [optResult],
  );

  const factorChartData = useMemo(
    () =>
      FACTORS.map((name, idx) => ({
        name,
        exposure: Number((optResult.factorExposures[idx] ?? 0).toFixed(3)),
        riskContrib: Number(
          ((optResult.riskDecomposition.factorContributions[idx] ?? 0) * 100).toFixed(2),
        ),
      })),
    [optResult],
  );

  const wealthChartData = useMemo(
    () =>
      backtest.cumulativeWealth.map((w, idx) => ({
        step: idx,
        wealth: Number((w * 100).toFixed(2)),
      })),
    [backtest],
  );

  return (
    <div className="flex flex-col gap-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
            Portfolio & Alternative Risk Premia Optimizer
          </h1>
          <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
            Live <code className="text-[var(--q-primary)]">@quanteon/core</code> multi-factor
            covariance estimation, convex allocation, risk decomposition, and rolling rebalance backtest.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setSeed((s) => s + 17)}
          className="q-glass rounded-xl px-3.5 py-2 text-xs font-semibold text-[var(--q-primary)] hover:border-[var(--q-primary)] cursor-pointer"
        >
          Resample Factor Regime (Seed {seed})
        </button>
      </div>

      {/* KPI Strip */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3.5">
        <StatTile
          label="Expected Return"
          value={`${(optResult.expectedReturn * 252 * 100).toFixed(2)}%`}
          sublabel="Annualized factor premia"
          icon={TrendingUp}
          accent="secondary"
        />
        <StatTile
          label="Annualized Risk"
          value={`${(optResult.expectedRisk * Math.sqrt(252) * 100).toFixed(2)}%`}
          sublabel={`Systematic: ${(optResult.riskDecomposition.systematicRisk * Math.sqrt(252) * 100).toFixed(2)}%`}
          icon={Shield}
          accent="primary"
        />
        <StatTile
          label="Backtest Sharpe"
          value={backtest.metrics.sharpeRatio.toFixed(2)}
          sublabel={`Hit rate: ${(backtest.metrics.hitRate * 100).toFixed(1)}%`}
          icon={Activity}
          accent="accent"
        />
        <StatTile
          label="Max Drawdown"
          value={`${(backtest.metrics.maxDrawdown * 100).toFixed(2)}%`}
          sublabel={`Total TC: ${(backtest.metrics.totalTransactionCosts * 10000).toFixed(1)} bps`}
          icon={Briefcase}
          accent="warning"
        />
      </div>

      {/* Strategy Selector & Controls */}
      <GlassCard
        title="Allocation Strategy & Optimization Controls"
        subtitle="Select a risk premia mandate and adjust risk aversion, constraints, and transaction costs"
        icon={Sliders}
      >
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 mb-5">
          {STRATEGIES.map((s) => {
            const active = s.id === strategy;
            return (
              <button
                key={s.id}
                type="button"
                onClick={() => setStrategy(s.id)}
                className={`rounded-xl border px-3 py-2.5 text-left transition-all cursor-pointer ${
                  active
                    ? "border-[var(--q-primary)] bg-[color-mix(in_srgb,var(--q-primary)_14%,transparent)] q-neon-glow"
                    : "border-[var(--q-border)] bg-[var(--q-bg-input)] hover:border-[var(--q-border-strong)]"
                }`}
              >
                <div className="text-xs font-semibold text-[var(--q-text)]">
                  {s.label}
                </div>
                <div className="mt-0.5 text-[10px] text-[var(--q-text-muted)] line-clamp-1">
                  {s.desc}
                </div>
              </button>
            );
          })}
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <RangeControl
            label="Risk Aversion (λ)"
            value={riskAversion}
            min={0.5}
            max={10}
            step={0.25}
            format={(v) => v.toFixed(2)}
            onChange={setRiskAversion}
          />
          <RangeControl
            label="Max Asset Weight"
            value={maxWeight}
            min={0.15}
            max={0.8}
            step={0.05}
            format={(v) => `${(v * 100).toFixed(0)}%`}
            onChange={setMaxWeight}
          />
          <RangeControl
            label="Linear Cost (bps)"
            value={costBps}
            min={0}
            max={40}
            step={1}
            format={(v) => `${v} bps`}
            onChange={setCostBps}
          />
          <RangeControl
            label="Rebalance Period"
            value={rebalFreq}
            min={5}
            max={60}
            step={5}
            format={(v) => `${v}d`}
            onChange={setRebalFreq}
          />
        </div>
      </GlassCard>

      {/* Charts Grid */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
        <GlassCard
          title="Optimal Portfolio Weights (%)"
          subtitle="Long-only constrained allocation across 8 multi-asset classes"
          icon={Briefcase}
          accent="primary"
        >
          <ChartFrame height={300}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <BarChart data={weightChartData} margin={{ top: 10, right: 16, left: 0, bottom: 32 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis
                  dataKey="name"
                  tick={{ fill: CHART_COLORS.muted, fontSize: 11 }}
                  angle={-24}
                  textAnchor="end"
                  interval={0}
                />
                <YAxis
                  tick={{ fill: CHART_COLORS.muted, fontSize: 11 }}
                  tickFormatter={(v) => `${v}%`}
                />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => `${v.toFixed(2)}%`} />} />
                <Bar dataKey="weight" name="Weight" radius={[8, 8, 0, 0]}>
                  {weightChartData.map((_, i) => (
                    <Cell
                      key={i}
                      fill={CHART_COLORS.series[i % CHART_COLORS.series.length]}
                    />
                  ))}
                </Bar>
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>

        <GlassCard
          title="Factor Exposures (Beta Loadings)"
          subtitle="Net systematic factor tilts across Market, Momentum, Value, Quality, and Low-Vol"
          icon={Layers}
          accent="accent"
        >
          <ChartFrame height={300}>
            <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
              <BarChart data={factorChartData} margin={{ top: 10, right: 16, left: 0, bottom: 16 }}>
                <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
                <XAxis dataKey="name" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <YAxis tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
                <Tooltip content={<GlassTooltip valueFormatter={(v) => v.toFixed(3)} />} />
                <Bar dataKey="exposure" name="Factor Exposure" fill={CHART_COLORS.accent} radius={[8, 8, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </ChartFrame>
        </GlassCard>
      </div>

      {/* Backtest Equity Curve */}
      <GlassCard
        title="Rolling Rebalance Wealth Trajectory (Indexed = 100)"
        subtitle={`Rebalanced every ${rebalFreq} periods using rolling 60-period factor model estimation`}
        icon={TrendingUp}
        accent="secondary"
      >
        <ChartFrame height={300}>
          <ResponsiveContainer width="100%" height="100%" minWidth={0} minHeight={240}>
            <AreaChart data={wealthChartData} margin={{ top: 10, right: 16, left: 0, bottom: 10 }}>
              <defs>
                <linearGradient id="rpWealthGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="var(--q-secondary)" stopOpacity={0.45} />
                  <stop offset="95%" stopColor="var(--q-secondary)" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke={CHART_COLORS.grid} vertical={false} />
              <XAxis dataKey="step" tick={{ fill: CHART_COLORS.muted, fontSize: 11 }} />
              <YAxis
                tick={{ fill: CHART_COLORS.muted, fontSize: 11 }}
                domain={["auto", "auto"]}
              />
              <Tooltip
                content={
                  <GlassTooltip
                    labelPrefix="Period "
                    valueFormatter={(v) => v.toFixed(2)}
                  />
                }
              />
              <Area
                type="monotone"
                dataKey="wealth"
                name="Portfolio Index"
                stroke={CHART_COLORS.secondary}
                strokeWidth={2.2}
                fill="url(#rpWealthGrad)"
              />
            </AreaChart>
          </ResponsiveContainer>
        </ChartFrame>
      </GlassCard>
    </div>
  );
};
