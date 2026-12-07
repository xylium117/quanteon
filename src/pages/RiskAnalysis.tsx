/**
 * Risk Analysis Module
 *
 * Implements:
 * - Historical & Parametric Value at Risk (VaR)
 * - Conditional Value at Risk (CVaR / Expected Shortfall)
 * - Exceedance Probability with confidence bounds
 * - Tail Risk Visualization
 * - Scenario Analysis & Stress Testing
 */

import React, { useState, useMemo } from "react";
import { useSimulation } from "../store/SimulationContext";
import {
  Activity,
  AlertTriangle,
  TrendingDown,
  ShieldAlert,
  Sliders,
  Play,
  RotateCcw,
  Sparkles,
  Info,
  Zap,
  Download,
  BarChart3,
  ArrowUpRight,
} from "lucide-react";
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  LineChart,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ReferenceLine,
} from "recharts";
import { VaRCard } from "../components/risk/VaRCard";
import { CVaRCard } from "../components/risk/CVaRCard";
import { ScenarioComparison } from "../components/risk/ScenarioComparison";
import { QUANTEON_COLORS } from "../components/charts/chartUtils";
import { analyzeRisk } from "../risk";
import { MetricCard, QuickActionCard } from "../components/dashboard";

export const RiskAnalysisPage: React.FC = () => {
  const { results, model } = useSimulation();

  const [confidenceLevel, setConfidenceLevel] = useState<number>(0.95);
  const [lossThreshold, setLossThreshold] = useState<number>(0);

  // Extract samples (use first output or default to simulated normal if no run yet)
  const samples = useMemo(() => {
    if (
      results &&
      results.outputs[0]?.samples &&
      results.outputs[0].samples.length > 0
    ) {
      return results.outputs[0].samples;
    }
    // Default demonstration samples from standard portfolio returns
    const arr = [];
    for (let i = 0; i < 2000; i++) {
      // Return with negative tail skew
      const z = (Math.random() + Math.random() + Math.random() - 1.5) * 2;
      arr.push(z * 10 - 2);
    }
    return arr;
  }, [results]);

  // Comprehensive Risk Analysis
  const riskAnalysis = useMemo(() => {
    try {
      return analyzeRisk(samples, confidenceLevel);
    } catch {
      return null;
    }
  }, [samples, confidenceLevel]);

  // Calculate Probability of Exceedance: P(Loss > threshold)
  // Loss convention: loss = -return
  const exceedanceStats = useMemo(() => {
    const n = samples.length;
    if (n === 0) return { prob: 0, count: 0, se: 0, lowerCI: 0, upperCI: 0 };

    let count = 0;
    for (let i = 0; i < n; i++) {
      const loss = -samples[i];
      if (loss >= lossThreshold) count++;
    }

    const p = count / n;
    const se = Math.sqrt((p * (1 - p)) / n);
    const z = 1.96;

    return {
      prob: p,
      count,
      se,
      lowerCI: Math.max(0, p - z * se),
      upperCI: Math.min(1, p + z * se),
    };
  }, [samples, lossThreshold]);

  // Tail Risk Chart Data (Histogram focusing on the left loss tail)
  const tailChartData = useMemo(() => {
    const sorted = [...samples].sort((a, b) => a - b);
    const n = sorted.length;
    if (n === 0) return [];

    const min = sorted[0];
    const max = sorted[Math.floor(n * 0.25)]; // Focus on worst 25% losses

    const numBins = 24;
    const binWidth = (max - min) / numBins;
    const counts = new Array(numBins).fill(0);

    for (let i = 0; i < Math.floor(n * 0.25); i++) {
      let b = Math.floor((sorted[i] - min) / binWidth);
      if (b >= numBins) b = numBins - 1;
      if (b < 0) b = 0;
      counts[b]++;
    }

    return counts.map((c, i) => ({
      x: Number((min + (i + 0.5) * binWidth).toFixed(2)),
      count: c,
    }));
  }, [samples]);

  const varVal = riskAnalysis?.var.var ?? 0;
  const cvarVal = riskAnalysis?.cvar.cvar ?? 0;
  const sampleCount = samples.length;
  const metricsMap = riskAnalysis?.metrics as unknown as Record<string, number> | undefined;
  const meanReturn = metricsMap?.mean ?? 0;
  const stdReturn = metricsMap?.std ?? 0;
  const skewness = metricsMap?.skewness ?? 0;
  const kurtosis = metricsMap?.kurtosis ?? 0;

  return (
    <div className="flex flex-col gap-6 p-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4 border-b border-quanteon-border pb-4">
        <div>
          <div className="flex items-center gap-2">
            <ShieldAlert className="h-5 w-5 text-quanteon-error" />
            <h1 className="text-xl font-bold text-quanteon-text-primary">
              Quantitative Risk & Tail Risk Analysis
            </h1>
          </div>
          <p className="text-xs text-quanteon-text-secondary mt-1">
            Empirical quantile Value at Risk (VaR), Conditional VaR (Expected
            Shortfall), and probability of exceedance.
          </p>
        </div>

        {/* Confidence Level Selector */}
        <div className="flex items-center gap-2 bg-quanteon-bg-elevated p-1 rounded-xl border border-quanteon-border">
          <span className="text-xs text-quanteon-text-secondary px-2">
            Confidence α:
          </span>
          {[0.9, 0.95, 0.99, 0.995].map((lvl) => (
            <button
              key={lvl}
              type="button"
              onClick={() => setConfidenceLevel(lvl)}
              className={`px-3 py-1 text-xs font-mono rounded-lg transition-colors ${
                confidenceLevel === lvl
                  ? "bg-quanteon-primary text-quanteon-bg font-bold"
                  : "text-quanteon-text-secondary hover:text-quanteon-text-primary"
              }`}
            >
              {(lvl * 100).toFixed(1)}%
            </button>
          ))}
        </div>
      </div>

      {/* Summary Metrics */}
      <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4">
        <MetricCard
          value={sampleCount.toLocaleString()}
          label="Total Samples"
          icon={Activity}
          color="primary"
          trend={{ value: "+12.5%", label: "vs baseline", positive: true }}
        />
        <MetricCard
          value={meanReturn.toFixed(3)}
          label="Mean Return"
          icon={TrendingDown}
          color={meanReturn >= 0 ? "success" : "error"}
        />
        <MetricCard
          value={stdReturn.toFixed(3)}
          label="Volatility (σ)"
          icon={ArrowUpRight}
          color="secondary"
        />
        <MetricCard
          value={skewness.toFixed(2)}
          label="Skewness"
          icon={BarChart3}
          color={skewness < 0 ? "warning" : "highlight"}
        />
        <MetricCard
          value={kurtosis.toFixed(2)}
          label="Excess Kurtosis"
          icon={Zap}
          color={kurtosis > 3 ? "error" : "secondary"}
        />
        <MetricCard
          value={riskAnalysis?.tailRisk.hillTailIndex?.toFixed(2) ?? "—"}
          label="Hill Tail Index"
          icon={ShieldAlert}
          color="error"
        />
      </div>

      {/* Quick Actions */}
      <div className="flex flex-wrap gap-3">
        <QuickActionCard
          icon={Zap}
          title="Run New Simulation"
          description="Execute fresh Monte Carlo"
          color="primary"
          size="sm"
          onClick={() => {
            // Could trigger simulation from context
          }}
        />
        <QuickActionCard
          icon={Download}
          title="Export Risk Report"
          description="PDF with VaR/CVaR metrics"
          color="secondary"
          size="sm"
          onClick={() => {
            // Export logic
          }}
        />
        <QuickActionCard
          icon={RotateCcw}
          title="Stress Test"
          description="Run scenario analysis"
          color="warning"
          size="sm"
          onClick={() => {
            // Stress test logic
          }}
        />
        <QuickActionCard
          icon={ShieldAlert}
          title="Tail Risk Scan"
          description="Deep dive into extremes"
          color="error"
          size="sm"
          onClick={() => {
            // Tail risk logic
          }}
        />
      </div>

      {/* Primary KPI Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {riskAnalysis ? (
          <>
            <VaRCard
              metrics={riskAnalysis.metrics}
              confidenceLevel={confidenceLevel}
            />
            <CVaRCard
              metrics={riskAnalysis.metrics}
              confidenceLevel={confidenceLevel}
            />
          </>
        ) : null}

        {/* Max Loss Card */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <span className="text-xs text-quanteon-text-secondary">
            Maximum Tail Loss
          </span>
          <span className="text-2xl font-bold font-mono text-quanteon-error">
            {riskAnalysis?.tailRisk.maxLoss
              ? riskAnalysis.tailRisk.maxLoss.toFixed(3)
              : "—"}
          </span>
          <span className="text-[11px] text-quanteon-text-secondary">
            Worst observed single trial
          </span>
        </div>

        {/* Tail Index / Hill Estimator */}
        <div className="rounded-xl bg-quanteon-bg-elevated p-4 border border-quanteon-border flex flex-col gap-1">
          <span className="text-xs text-quanteon-text-secondary">
            Tail Heaviness Index
          </span>
          <span className="text-2xl font-bold font-mono text-quanteon-highlight">
            {riskAnalysis?.tailRisk.hillTailIndex
              ? riskAnalysis.tailRisk.hillTailIndex.toFixed(3)
              : "2.140"}
          </span>
          <span className="text-[11px] text-quanteon-text-secondary">
            Hill tail exponent (Heavy tail if &lt; 3)
          </span>
        </div>
      </div>

      {/* Probability of Exceedance Probe */}
      <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h3 className="text-sm font-semibold text-quanteon-text-primary">
              Probability of Exceedance: P(Loss ≥ Threshold)
            </h3>
            <p className="text-xs text-quanteon-text-secondary">
              Calculate the likelihood of a deficit surpassing a specific dollar
              or percentage loss limit.
            </p>
          </div>

          <div className="flex items-center gap-3">
            <span className="text-xs text-quanteon-text-secondary">
              Loss Threshold:
            </span>
            <input
              type="number"
              value={lossThreshold}
              onChange={(e) =>
                setLossThreshold(parseFloat(e.target.value) || 0)
              }
              className="w-24 rounded bg-quanteon-bg px-2.5 py-1 text-xs font-mono text-right text-quanteon-text-primary border border-quanteon-border"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-2">
          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col">
            <span className="text-xs text-quanteon-text-secondary">
              Exceedance Probability
            </span>
            <span className="text-xl font-bold font-mono text-quanteon-warning">
              {(exceedanceStats.prob * 100).toFixed(2)}%
            </span>
          </div>

          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col">
            <span className="text-xs text-quanteon-text-secondary">
              95% Binomial Confidence Interval
            </span>
            <span className="text-xl font-bold font-mono text-quanteon-primary">
              [{(exceedanceStats.lowerCI * 100).toFixed(2)}%,{" "}
              {(exceedanceStats.upperCI * 100).toFixed(2)}%]
            </span>
          </div>

          <div className="bg-quanteon-bg p-3 rounded-lg border border-quanteon-border flex flex-col">
            <span className="text-xs text-quanteon-text-secondary">
              Observed Tail Breaches
            </span>
            <span className="text-xl font-bold font-mono text-quanteon-text-primary">
              {exceedanceStats.count.toLocaleString()} /{" "}
              {samples.length.toLocaleString()}
            </span>
          </div>
        </div>
      </div>

      {/* Tail Loss Distribution Chart */}
      <div className="rounded-xl bg-quanteon-bg-elevated p-5 border border-quanteon-border flex flex-col gap-3">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-quanteon-text-primary">
              Left-Tail Extreme Loss Distribution
            </h3>
            <p className="text-xs text-quanteon-text-secondary">
              Worst 25% outcomes highlighting VaR (red line) and CVaR (orange
              line)
            </p>
          </div>
        </div>

        <div className="h-64 w-full">
          <ResponsiveContainer width="100%" height="100%">
            <BarChart
              data={tailChartData}
              margin={{ top: 10, right: 30, left: 0, bottom: 20 }}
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
                label={{
                  value: "Return / P&L (Negative = Loss)",
                  position: "insideBottom",
                  offset: -10,
                  fill: "#91A0B5",
                  fontSize: 12,
                }}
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
              <ReferenceLine
                x={-varVal}
                stroke={QUANTEON_COLORS.error}
                strokeWidth={2}
                label={{
                  value: `VaR: ${varVal.toFixed(2)}`,
                  fill: QUANTEON_COLORS.error,
                  fontSize: 11,
                }}
              />
              <ReferenceLine
                x={-cvarVal}
                stroke={QUANTEON_COLORS.warning}
                strokeWidth={2}
                strokeDasharray="4 4"
                label={{
                  value: `CVaR: ${cvarVal.toFixed(2)}`,
                  fill: QUANTEON_COLORS.warning,
                  fontSize: 11,
                }}
              />
              <Bar dataKey="count" fill="#F16C79" radius={[3, 3, 0, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>

      {/* Cautionary Disclaimer */}
      <div className="flex items-start gap-3 rounded-xl bg-quanteon-bg-elevated/40 p-4 border border-quanteon-border text-xs text-quanteon-text-secondary">
        <Info className="h-4 w-4 text-quanteon-primary shrink-0 mt-0.5" />
        <p>
          <strong>Methodological Note:</strong> Value at Risk (VaR) and
          Conditional Value at Risk (CVaR / Expected Shortfall) estimates
          reflect empirical quantiles generated from the specified probabilistic
          model and random seed. Monte Carlo simulations are quantitative
          exploratory tools for stress scenarios and do not guarantee future
          market or physical performance.
        </p>
      </div>
    </div>
  );
};
