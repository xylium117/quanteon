import React from "react";
import {
  BookOpen,
  FlaskConical,
  Briefcase,
  Activity,
  Database,
  Atom,
  Cpu,
} from "lucide-react";
import { GlassCard } from "../components/GlassPrimitives";

const MODULES = [
  {
    pkg: "@quanteon/core",
    title: "Stochastic Simulation & Risk Engine",
    icon: FlaskConical,
    items: [
      "Xoshiro256** PRNG + Box-Muller + 15 continuous & discrete probability distributions",
      "Quasi-Monte Carlo (Sobol, Halton), Latin Hypercube, Antithetic, and Stratified variance reduction",
      "Coherent Risk Analytics: Historical/Monte Carlo VaR, CVaR (Expected Shortfall), Skewness, Excess Kurtosis",
      "Sensitivity Engine: One-At-A-Time Tornado shocks, Pearson & Spearman rank correlation attribution",
    ],
  },
  {
    pkg: "@quanteon/core · portfolio",
    title: "Portfolio & Alternative Risk Premia",
    icon: Briefcase,
    items: [
      "RiskPremiaOptimizer: Risk Parity, ERC, Min Variance, Max Diversification, Factor Tilt, Multi-Factor",
      "Factor Model Builder: Multi-factor covariance decomposition (systematic vs idiosyncratic variance)",
      "Rolling Rebalance Backtester with Linear, Quadratic, Almgren-Chriss, and Square-Root transaction costs",
      "Robust, Graph-Laplacian, Deep Portfolio, and MPC Multi-Period solvers",
    ],
  },
  {
    pkg: "@quanteon/core/advanced",
    title: "Advanced Quantitative Research Lab",
    icon: Atom,
    items: [
      "Spectral-Markovian Rough Bergomi (SM-rBergomi): O(M·N) exponential lift + adaptive stress Hurst H(v_t)",
      "Path Signatures & Sig-MMD: Lead-lag transform, Chen's identity truncated tensor signatures, log-signatures",
      "Fourier Neural Operator (1D FFT) & Martingale-Constrained Neural SDE with exact E[e^-rT S_T] = S_0",
      "PIMC-SQA Quantum-Inspired QUBO Annealing, Chebyshev QAE, and NOTEARS Causal DAG + Pearl do-Calculus",
    ],
  },
  {
    pkg: "@quanteon/backtest",
    title: "Event-Driven Backtest & Microstructure",
    icon: Activity,
    items: [
      "Deterministic binary min-heap EventEngine with nanosecond-ordered priority dispatch",
      "Full L2 OrderBook reconstruction, QueuePositionCalculator, and AdvancedFillModel",
      "Almgren-Chriss optimal execution trajectory & Square-Root / Transient market impact models",
      "MultiVenueRouter (NBBO, split-liquidity) + Walk-Forward & Purged K-Fold cross-validation",
    ],
  },
  {
    pkg: "@quanteon/data",
    title: "Market Data Fabric & Synthetic Generators",
    icon: Database,
    items: [
      "Seeded SyntheticDataGenerator: GBM, Heston Stochastic Volatility, Merton Jump-Diffusion, Hawkes ticks",
      "Point-in-Time FeatureStore with built-in SMA, EMA, RSI, Realized Volatility, and Momentum",
      "7 Market Data Providers: Yahoo Finance, Binance, Coinbase, Alpha Vantage, Polygon, Twelve Data, Mock",
      "3 Storage Backends: In-Memory, Parquet file storage, and DuckDB embedded OLAP",
    ],
  },
  {
    pkg: "@quanteon/gpu",
    title: "WebGPU & Parallel Compute Accelerator",
    icon: Cpu,
    items: [
      "WGSL compute pipeline cache, GPU buffer pooling, and optimal workgroup dispatch planner",
      "Seamless WebGPU → CPU fallback executor for Monte Carlo path generation and statistical reduction",
    ],
  },
];

export const DocumentationPage: React.FC = () => (
  <div className="flex flex-col gap-5">
    <div>
      <h1 className="text-xl sm:text-2xl font-bold tracking-tight text-[var(--q-text)]">
        Scientific & Architecture Documentation
      </h1>
      <p className="mt-0.5 text-xs sm:text-sm text-[var(--q-text-muted)]">
        Reference guide to the full TypeScript monorepo powering Quanteon.
      </p>
    </div>

    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
      {MODULES.map((m) => (
        <GlassCard key={m.pkg} title={m.title} subtitle={m.pkg} icon={m.icon}>
          <ul className="flex flex-col gap-2 text-xs leading-relaxed text-[var(--q-text-muted)]">
            {m.items.map((item, idx) => (
              <li key={idx} className="flex items-start gap-2">
                <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--q-primary)]" />
                <span>{item}</span>
              </li>
            ))}
          </ul>
        </GlassCard>
      ))}
    </div>

    <GlassCard title="Keyboard Shortcuts" icon={BookOpen} accent="accent">
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
        <div className="flex items-center justify-between rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-2.5">
          <span className="text-[var(--q-text-muted)]">Open Command Palette</span>
          <kbd className="rounded bg-white/10 px-2 py-0.5 font-mono text-[11px]">⌘K / Ctrl+K</kbd>
        </div>
        <div className="flex items-center justify-between rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-2.5">
          <span className="text-[var(--q-text-muted)]">Close Floating Modal</span>
          <kbd className="rounded bg-white/10 px-2 py-0.5 font-mono text-[11px]">Esc</kbd>
        </div>
        <div className="flex items-center justify-between rounded-xl border border-[var(--q-border)] bg-[var(--q-bg-input)] px-3 py-2.5">
          <span className="text-[var(--q-text-muted)]">Run Simulation</span>
          <kbd className="rounded bg-white/10 px-2 py-0.5 font-mono text-[11px]">Top Bar ▶</kbd>
        </div>
      </div>
    </GlassCard>
  </div>
);
