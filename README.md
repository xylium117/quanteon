<div align="center">

# QUANTEON

**A Modular Quantitative Finance, Stochastic Simulation, and Numerical Computing Ecosystem**

[![CI](https://github.com/xylium117/quanteon/actions/workflows/ci.yml/badge.svg)](https://github.com/xylium117/quanteon/actions/workflows/ci.yml)
[![TypeScript CI](https://github.com/xylium117/quanteon/actions/workflows/typescript.yml/badge.svg)](https://github.com/xylium117/quanteon/actions/workflows/typescript.yml)
[![Documentation](https://github.com/xylium117/quanteon/actions/workflows/docs.yml/badge.svg)](https://xylium117/quanteon)
[![Rust 1.82+](https://img.shields.io/badge/rust-1.82%2B-orange.svg)](https://www.rust-lang.org)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](LICENSE)

[Documentation Portal](https://xylium117.github.io/quanteon/) &bull; [Scientific Wiki (12 Chapters)](./docs/ts/index.html) &bull; [Architecture](./ARCHITECTURE.md) &bull; [Changelog](./CHANGELOG.md)

</div>

---

## Table of Contents

1. [Introduction](#1-introduction)
2. [Core Engineering Philosophy](#2-core-engineering-philosophy)
3. [Core Capabilities](#3-core-capabilities)
4. [Mathematical Foundations](#4-mathematical-foundations)
5. [System Architecture](#5-system-architecture)
6. [Technology Stack](#6-technology-stack)
7. [Installation](#7-installation)
8. [Quick Start](#8-quick-start)
9. [Usage Examples](#9-usage-examples)
10. [Performance & Numerical Reliability](#10-performance-and-numerical-reliability)
11. [Testing & Validation](#11-testing-and-validation)
12. [Documentation & Scientific Wiki](#12-documentation-and-scientific-wiki)
13. [Roadmap](#13-roadmap)
14. [Contributing](#14-contributing)
15. [License](#15-license)
16. [References](#16-references)

---

## 1. Introduction

**Quanteon** is a dual-stack quantitative finance, stochastic simulation, and numerical computing ecosystem implemented across a **Rust workspace** (`quantcore`, `qdata`, `qallocation`, `qalibrate`, `qexec`, `qvizz`, `qnt`, `quanteon-api`) and a **TypeScript monorepo** (`@quanteon/core`, `@quanteon/backtest`, `@quanteon/data`, `@quanteon/gpu`, `@quanteon/wasm`, `@quanteon/app`).

Modern quantitative analysis requires solving coupled problems across probability theory, numerical integration, convex optimization, statistical inference, and discrete-event microstructure simulation. Replacing uncertain inputs with single-point averages introduces systematic bias in nonlinear systems due to Jensen's inequality ($\mathbb{E}[f(X)] \ne f(\mathbb{E}[X])$), while ad-hoc scripts frequently conflate data ingestion, mathematical modeling, and execution assumptions—introducing look-ahead bias or numerical instability.

Quanteon addresses these challenges by separating **foundational mathematical kernels** from **domain-specific engines** and **interactive visualization**. Researchers, quantitative analysts, and numerical computing engineers can use individual libraries standalone (e.g., `quantcore` for distributions and RNG, `@quanteon/core` for Monte Carlo and AAD, or `@quanteon/backtest` for event-driven execution) or compose the full stack through the `qnt` CLI and the browser-based `@quanteon/app` Simulation Studio.

---

## 2. Core Engineering Philosophy

Every component in Quanteon is governed by six architectural principles verified in the codebase:

- **Mathematical Correctness & Explicit Hypotheses**: Estimators, solvers, and statistical tests are implemented from established primary literature rather than heuristic approximations. Where closed-form expressions are unavailable (e.g., incomplete Gamma/Beta CDFs, Broadie–Kaya Heston characteristic inversion), numerical algorithms explicitly bound approximation error.
- **Numerical Stability by Construction**: Online moments use Terriberry–Pébay / Welford centered recurrences to prevent floating-point catastrophic cancellation; log-probabilities and Lanczos $\ln\Gamma(z)$ avoid underflow/overflow; and expression `exp(x)` evaluations clamp arguments to $[-700, 700]$.
- **Deterministic Reproducibility**: Stochastic engines accept explicit integer or string seeds mapped into deterministic pseudo-random generators (`Xoshiro128**` / `SplitMix32` in TypeScript; `PCG64`, `ChaCha`, `Philox` in Rust) and deterministic tie-breaking event queues.
- **Zero-Native-Dependency Portability in TypeScript**: All TypeScript solvers—including convex/robust portfolio optimization, `PAR1`-framed Parquet files, and embedded SQL OLAP storage—execute in pure TypeScript over `Float64Array`/`Float32Array` buffers without C/C++ native bindings (`OSQP` was explicitly removed from both `qallocation` and TypeScript).
- **Strict Causal Point-in-Time (PIT) Integrity**: Bitemporal timestamps (`eventTime` vs. `asOfTime`), trailing feature windows, binary min-heap event ordering, and Purged/Combinatorial Cross-Validation eliminate look-ahead bias.
- **Explicit Distinction of Runtime Tiers**: Hardware acceleration bridges (`@quanteon/gpu`, `@quanteon/wasm`) probe host capabilities at runtime and fall back cleanly to verified CPU implementations.

---

## 3. Core Capabilities

### Probability & Distributions
- **Rust (`quantcore`) & TypeScript (`@quanteon/core`)**: Continuous and discrete probability families with analytical PDF/PMF, CDF, quantile/inverse-CDF, analytical moments, parameter validation, and exact/rejection samplers.
- **Implemented TypeScript Catalog (18 distributions)**: 11 continuous (`uniform`, `normal`, `exponential`, `gamma` via Marsaglia–Tsang, `beta`, `weibull`, `lognormal`, `triangular`, `chi-square`, `student-t`, `f-distribution`) and 7 discrete (`bernoulli`, `binomial`, `poisson`, `geometric`, `negative-binomial`, `discrete-uniform`, `categorical`). *(Note: `Cauchy`, `Laplace`, `Pareto`, and `Hypergeometric` are not currently implemented in `@quanteon/core`.)*

### Statistical Computing & Tail Risk
- **Online Moments**: One-pass Terriberry–Pébay 4th-order central moment accumulators (`StatisticalAccumulator`), Vitter Algorithm R reservoir quantiles, and adaptive histograms (exact discrete binning for $\le 12$ unique values; Freedman–Diaconis rule for continuous data).
- **Dependence & Inference**: Pearson $r$, Spearman $\rho$, Kendall $\tau$, partial correlation matrices, Kolmogorov–Smirnov tests (`quantcore`), and Sobol/Saltelli global sensitivity indices.
- **Coherent Tail Risk**: Historical, Parametric, and Bootstrap Value-at-Risk ($\text{VaR}_\alpha$), Conditional Value-at-Risk ($\text{CVaR}_\alpha$ / Expected Shortfall), Hill tail-index estimation, and Peaks-Over-Threshold Generalized Pareto Distribution (GPD) fitting.

### Monte Carlo Simulation & Differentiable Greeks
- **Sampling & Variance Reduction**: Standard IID (`Xoshiro128**`), Stratified Sampling with Neyman allocation, Latin Hypercube Sampling (LHS), Antithetic Variates, Control Variates ($\beta^*$), Cross-Entropy Importance Sampling, and Quasi-Monte Carlo (Sobol with Joe–Kuo direction numbers, Halton, Faure, Owen scrambling).
- **Exact SDEs & AAD**: Exact GBM, exact CIR non-central $\chi^2$, Broadie–Kaya exact Heston, Pathwise & Likelihood-Ratio Greeks ($\Delta, \Gamma, \nu, \rho, \Theta$, Vanna, Volga), and reverse-mode tape-based Adjoint Algorithmic Differentiation (`adjointAD.ts`).

### Portfolio Optimization & Frontier Research
- **6-Tier Portfolio Engine (`@quanteon/core/portfolio` & `qallocation`)**: Classical convex objectives (Mean–Variance, analytical GMV, Max Sharpe, Rockafellar–Uryasev CVaR, Risk Parity / ERC, Max Diversification, Entropy), Distributionally Robust Optimization (Box, Ellipsoidal, Wasserstein, KL Divergence, Factor ambiguity sets), Graph & Hierarchical Risk Parity (HRP, Louvain modularity), Pure-TS Deep Tensor/MLP/LSTM/Attention allocators, Multi-Period MPC, and Alternative Risk Premia OLS factor models.
- **Frontier Research (`@quanteon/core/advanced`)**: Spectral-Markovian Rough Bergomi ($O(MN)$ Laplace lift), Path Signatures & Signature-Kernel MMD, 1D Spectral Fourier Neural Operators & Martingale Neural SDEs, Trotter–Suzuki Simulated Quantum Annealing for QUBO & MPS Tensor-Train contractions, and Causal Inference (Double/Debiased ML, NOTEARS DAG discovery, Pearl `do`-calculus).

### Market Data & Event-Driven Backtesting
- **Data Fabric (`@quanteon/data` & `qdata`)**: 7 providers (`yahoo`, `binance`, `coinbase`, `alpha_vantage`, `polygon`, `twelve_data`, `mock`), Brownlees–Gallo tick outlier filtering, Lee–Ready trade signing, bitemporal alternative-data fusion, synthetic SDE/Hawkes generators, binary-search PIT `FeatureStore`, and Memory/Parquet/DuckDB storage.
- **Backtesting (`@quanteon/backtest` & `qexec`)**: Deterministic $\mathcal{O}(\log N)$ binary min-heap event engine, L2 FIFO `OrderBook`, latency/queue-position fill models, Almgren–Chriss & Square-Root market impact, per-venue log-log OLS calibration, multi-venue Smart Order Routing (5 policies), and Walk-Forward / Purged K-Fold / Combinatorial Purged Cross-Validation (CPCV).

---

## 4. Mathematical Foundations

Quanteon translates formal probability, stochastic calculus, and convex optimization into executable numerical routines. Below are the core mathematical structures; complete proofs and derivations reside in the [Quanteon Scientific Wiki](./docs/ts/index.html).

### Probability Space & Expectation

All stochastic experiments are defined on a probability space $(\Omega, \mathcal{F}, \mathbb{P})$, where $\Omega$ is the sample space, $\mathcal{F} \subseteq 2^\Omega$ is a $\sigma$-algebra of measurable events, and $\mathbb{P}: \mathcal{F} \to [0, 1]$ is a countably additive probability measure. For an $\mathcal{F}$-measurable integrable random variable $X: \Omega \to \mathbb{R}$ ($\mathbb{E}[|X|] < \infty$), its expected value and dispersion are:

$$\mathbb{E}[X] = \int_{\Omega} X(\omega)\,d\mathbb{P}(\omega), \qquad \operatorname{Var}(X) = \mathbb{E}\!\left[(X - \mathbb{E}[X])^2\right]$$

where $\operatorname{Var}(X)$ exists whenever $X \in L^2(\Omega, \mathcal{F}, \mathbb{P})$. Joint linear dependence between two square-integrable variables $X, Y$ is measured by covariance $\operatorname{Cov}(X, Y) = \mathbb{E}[(X - \mathbb{E}[X])(Y - \mathbb{E}[Y])]$ (noting that $\operatorname{Cov}(X, Y) = 0$ is necessary but not sufficient for statistical independence).

### Monte Carlo Estimation & Variance Reduction

For IID random variables $X_1, \dots, X_N$ with common mean $\mu$ and finite variance $\sigma^2 < \infty$, the crude Monte Carlo estimator and its variance satisfy:

$$\widehat{\mu}_N = \frac{1}{N} \sum_{i=1}^{N} X_i, \qquad \operatorname{Var}(\widehat{\mu}_N) = \frac{\sigma^2}{N}$$

Root-mean-square error shrinks at rate $\sigma N^{-1/2}$ independently of dimension $d$. Variance reduction modules in `@quanteon/core/sampling` accelerate convergence either by inducing negative correlation (Antithetic Variates, Control Variates) or by replacing random draws with low-discrepancy sequences bounded by the Koksma–Hlawka inequality.

### Constrained Portfolio Optimization

Given expected asset returns $\boldsymbol{\mu} \in \mathbb{R}^n$ and symmetric positive-definite covariance matrix $\boldsymbol{\Sigma} \in \mathbb{S}_{++}^n$, the Global Minimum Variance and Mean–Variance problems optimize simplex weights $\mathbf{w} \in \mathbb{R}^n$:

$$\min_{\mathbf{w} \in \mathbb{R}^n} \mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w} \quad \text{subject to} \quad \mathbf{1}^\top \mathbf{w} = 1, \quad \mathbf{w} \ge \mathbf{0}$$

Here $\mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w}$ is portfolio return variance, $\mathbf{1}^\top \mathbf{w} = 1$ enforces full capital allocation, and $\mathbf{w} \ge \mathbf{0}$ enforces long-only feasibility via KKT / projected-gradient solvers in `@quanteon/core/portfolio` and `qallocation`.

---

## 5. System Architecture

Quanteon's dual workspace separates low-level numerical primitives from domain engines and user interfaces:

```mermaid
flowchart LR
    subgraph Rust["Rust Workspace"]
        QC["quantcore\nRNG · Distributions · Stats · Pricing"]
        QD["qdata\nProviders · Storage · Validation"]
        QA["qallocation\nOptimization · Risk · Greeks"]
        QAL["qalibrate\nMLE · Bayesian · 21 Models"]
        QE["qexec\nDES Backtesting · Execution"]
        QV["qvizz\nSVG · Plotly · WebGL2"]
        QN["qnt\nUnified CLI · TUI · Pipelines"]

        QD --> QC
        QA --> QC
        QAL --> QC & QD & QA
        QE --> QC & QD & QA
        QV --> QC & QD & QA & QAL & QE
        QN --> QC & QD & QA & QAL & QE & QV
    end

    subgraph TS["TypeScript Monorepo (@quanteon/*)"]
        CORE["@quanteon/core\nSimulation · QMC · AAD · Risk · Portfolio · Advanced"]
        DATA["@quanteon/data\n7 Providers · Cleaning · PIT FeatureStore · Storage"]
        BT["@quanteon/backtest\nMin-Heap DES · L2 Book · Almgren-Chriss · CPCV"]
        GPU["@quanteon/gpu\nWebGPU Bridge & CPUExecutor"]
        WASM["@quanteon/wasm\nWASM SIMD128 Loader ABI"]
        APP["@quanteon/app\n14-Page Interactive Research Studio"]

        CORE --> BT & GPU & APP
        WASM -.-> CORE
        DATA --> APP
        BT --> APP
        GPU --> APP
    end
```

- **Rust Crates**: `quantcore` provides foundational math; `qdata`, `qallocation`, `qalibrate`, and `qexec` implement domain pipelines; `qvizz` handles rendering; and `qnt` exposes the unified CLI and TUI.
- **TypeScript Packages**: `@quanteon/core` mirrors and extends the mathematical kernel into browser/Node environments; `@quanteon/data` and `@quanteon/backtest` provide zero-native-dependency ingestion and microstructure replay; `@quanteon/gpu` and `@quanteon/wasm` provide hardware bridges with active CPU fallbacks; and `@quanteon/app` unifies all 14 interactive workbenches.

---

## 6. Technology Stack

| Layer | Rust Workspace | TypeScript Monorepo |
| :--- | :--- | :--- |
| **Toolchain & Language** | Rust 1.82+ (Edition 2021) | TypeScript `~7.0.2`, Node.js 20+ / 22+ |
| **Linear Algebra & Math** | `nalgebra`, `libm`, `num-traits` | Pure-TS `Float64Array` / `Float32Array` kernels |
| **Parallelism & Concurrency** | `rayon`, `tokio` | Web Workers (`WorkerPool`), `SharedArrayBuffer` + `Atomics` |
| **Data & Storage** | `arrow`, `parquet`, `object_store`, `rusqlite` | Pure-TS `MemoryStorage`, `PAR1` `ParquetStorage`, embedded `DuckDBStorage` |
| **CLI, API & Frontend** | `clap`, `ratatui`, `axum`, `tonic` | React 19, Vite 8, Tailwind CSS v4, Recharts, KaTeX, Framer Motion |
| **Testing & Linting** | `cargo test`, `cargo nextest`, `proptest`, `criterion` | `vitest`, `tsc -b`, `oxlint` |

---

## 7. Installation

### Prerequisites

- **Rust Toolchain**: Rust `1.82` or newer (`rustup update stable`).
- **Node.js**: Node.js `20+` (or `22+`) with `npm`.

### Clone & Build

```bash
git clone https://github.com/xylium117/quanteon.git
cd quanteon
```

**Build the Rust workspace:**

```bash
cargo build --workspace
```

**Install and build the TypeScript monorepo:**

```bash
npm install
npm run build -w @quanteon/app
```

---

## 8. Quick Start

### Rust (`quantcore` & `qnt`)

```rust
use quantcore::rng::{create_rng, RngType};
use quantcore::distributions::{Distribution, Normal};

fn main() {
    let mut rng = create_rng(RngType::Pcg64, Some(42));
    let normal = Normal::new(0.0, 1.0).expect("valid parameters");
    let draws: Vec<f64> = (0..1_000).map(|_| normal.sample(&mut *rng)).collect();
    let mean = draws.iter().sum::<f64>() / draws.len() as f64;
    println!("Sample mean (N=1000): {mean:.4}");
}
```

### TypeScript (`@quanteon/core`)

```ts
import { createRNG, getDistribution, StatisticalAccumulator } from "@quanteon/core";

const rng = createRNG(42);
const normal = getDistribution("normal");
const acc = new StatisticalAccumulator();

for (let i = 0; i < 10_000; i++) {
  acc.push(normal.sample({ mean: 0, stdDev: 1 }, rng));
}

const stats = acc.computeDescriptiveStatistics(0.95);
console.log(`Mean: ${stats.mean.toFixed(4)}, StdDev: ${stats.standardDeviation.toFixed(4)}`);
```

### Launch the Interactive Web Studio (`@quanteon/app`)

```bash
npm run dev
```

---

## 9. Usage Examples

### Portfolio Optimization (`@quanteon/core/portfolio`)

```ts
import { optimizeRiskParity } from "@quanteon/core";

const covariance = [
  [0.04, 0.01, 0.005],
  [0.01, 0.09, 0.012],
  [0.005, 0.012, 0.0225],
];

const weights = optimizeRiskParity(covariance);
console.log("Equal Risk Contribution Weights:", weights);
```

### Event-Driven Backtesting (`@quanteon/backtest`)

```ts
import { AlmgrenChrissModel } from "@quanteon/backtest";

const ac = new AlmgrenChrissModel({
  permanentImpact: 0.1,
  temporaryImpact: 0.05,
  volatility: 0.02,
  riskAversion: 1e-6,
});
const schedule = ac.computeOptimalSchedule(10_000, 10);
console.log("Optimal liquidation slices:", schedule);
```

For full worked derivations and additional API examples, see [Chapter 6 (Portfolio Optimization)](./docs/ts/content/06-portfolio.md) and [Chapter 8 (Event-Driven Backtesting)](./docs/ts/content/08-backtesting.md).

---

## 10. Performance and Numerical Reliability

- **Online Numerics**: `StatisticalAccumulator` uses Terriberry–Pébay single-pass recurrences in `Float64Array`/`number` precision to compute moments up to 4th order without catastrophic cancellation.
- **Seeded PRNG**: `@quanteon/core` uses pure 32-bit unsigned `Xoshiro128**` seeded via `SplitMix32`, emitting full 53-bit IEEE-754 floats on `[0, 1)` without `BigInt` heap allocations.
- **Tiered Evaluation & Zero-Copy**: `JITEvaluator` compiles hot AST expressions; `Float64ArrayPool` and lock-free `Atomics` `RingBuffer` over `SharedArrayBuffer` minimize allocation pressure across Web Workers.
- **Hardware Bridges**: `@quanteon/gpu` provides reference WGSL shaders and automatically routes execution through `CPUExecutor` (exact GBM and Euler–Maruyama Heston over `Float32Array`) when WGSL compute shaders are unbundled or `navigator.gpu` is unavailable. `@quanteon/wasm` exposes a SIMD128 loader ABI with pure-TypeScript `@quanteon/core/simd` fallback.

---

## 11. Testing & Validation

Scientific software requires verifying both **algebraic invariants** (e.g., simplex weights $\sum w_i = 1$, exact analytical moments, finite-difference vs. AAD Greek agreement) and **statistical convergence**.

**Run the Rust workspace test suite:**

```bash
cargo test --workspace
```

**Run the TypeScript typecheck, linter, and Vitest suite:**

```bash
npm run typecheck
npx oxlint --deny-warnings packages/app packages/backtest packages/core packages/data packages/gpu packages/wasm
npm run test
```

The TypeScript workspace currently passes `288` Vitest unit and integration tests across `@quanteon/core` (238), `@quanteon/backtest` (20), `@quanteon/data` (20), and `@quanteon/gpu` (10).

---

## 12. Documentation & Scientific Wiki

The complete 12-chapter mathematical textbook and technical specification is hosted on GitHub Pages at **[https://xylium117.github.io/quanteon/](https://xylium117.github.io/quanteon/)** and stored locally under [`docs/`](./docs/index.html):

| Chapter | Topic | Link |
| :--- | :--- | :--- |
| **Ch. 1** | System Architecture & Computational Philosophy | [`01-overview.md`](./docs/ts/content/01-overview.md) |
| **Ch. 2** | Probability Foundations, PRNG Theory, Distributions & Online Statistics | [`02-probability-and-rng.md`](./docs/ts/content/02-probability-and-rng.md) |
| **Ch. 3** | Monte Carlo Integration, Variance Reduction & Quasi-Monte Carlo | [`03-monte-carlo-and-qmc.md`](./docs/ts/content/03-monte-carlo-and-qmc.md) |
| **Ch. 4** | Exact SDE Simulation, Differentiable Monte Carlo & Adjoint AD | [`04-sde-and-differentiable-mc.md`](./docs/ts/content/04-sde-and-differentiable-mc.md) |
| **Ch. 5** | Coherent Tail Risk, Extreme Value Theory & Global Sensitivity | [`05-risk-and-sensitivity.md`](./docs/ts/content/05-risk-and-sensitivity.md) |
| **Ch. 6** | Portfolio Optimization, Robust Allocation, Graph, Deep & MPC | [`06-portfolio.md`](./docs/ts/content/06-portfolio.md) |
| **Ch. 7** | Frontier Quantitative Research Methods | [`07-advanced-research.md`](./docs/ts/content/07-advanced-research.md) |
| **Ch. 8** | Event-Driven Backtesting, Market Microstructure & Validation | [`08-backtesting.md`](./docs/ts/content/08-backtesting.md) |
| **Ch. 9** | Market Data Fabric, Cleaning, Bitemporal Fusion & Storage | [`09-data-fabric.md`](./docs/ts/content/09-data-fabric.md) |
| **Ch. 10** | Systems Architecture: AST/JIT, SIMD, Zero-Copy Memory, GPU, WASM & Studio | [`10-systems-and-platform.md`](./docs/ts/content/10-systems-and-platform.md) |
| **Ch. 11** | Master Academic Bibliography (APA 7th Edition) | [`11-references.md`](./docs/ts/content/11-references.md) |

---

## 13. Roadmap

| Status | Area | Details |
| :--- | :--- | :--- |
| **Implemented** | Core Simulation, Portfolio, Backtest, Data, Web Studio | 18 distributions, QMC, AAD, VaR/CVaR/GPD, 6-tier portfolio engine, 5 frontier research modules, 7 data providers, L2/Almgren–Chriss/CPCV backtester, 14-page studio |
| **Reference / CPU Fallback** | `@quanteon/gpu` & `@quanteon/wasm` | Reference WGSL shaders and WASM SIMD loader ABI implemented; runtime transparently executes verified CPU typed-array paths |
| **Planned** | Additional Distributions & Multi-Node Cluster | `Cauchy`, `Laplace`, `Pareto`, `Hypergeometric` distributions; multi-node networked cluster coordination in `WorkerPool` |

---

## 14. Contributing

Contributions are welcome. Before opening a pull request, please review [CONTRIBUTING.md](.github/CONTRIBUTING.md).

1. Fork the repository and create a feature branch from `main`.
2. Ensure all Rust (`cargo test --workspace`) and TypeScript (`npm run typecheck`, `oxlint --deny-warnings`, `npm run test`) checks pass.
3. Contributions introducing mathematical algorithms or numerical estimators must document their mathematical hypotheses, cite authoritative references, address edge-case numerical stability, and include unit/property tests.

---

## 15. License

Licensed under the **MIT License** (see [LICENSE](LICENSE)) or **Apache License, Version 2.0**, as specified in the workspace manifests.

---

## 16. References

- Almgren, R., & Chriss, N. (2001). Optimal execution of portfolio transactions. *Journal of Risk*, *3*(2), 5–39. https://doi.org/10.21314/JOR.2001.041
- Artzner, P., Delbaen, F., Eber, J.-M., & Heath, D. (1999). Coherent measures of risk. *Mathematical Finance*, *9*(3), 203–228. https://doi.org/10.1111/1467-9965.00068
- Blackman, D., & Vigna, S. (2021). Scrambled linear pseudorandom number generators. *ACM Transactions on Mathematical Software*, *47*(4), Article 36, 1–32. https://doi.org/10.1145/3460772
- Broadie, M., & Kaya, Ö. (2006). Exact simulation of stochastic volatility and other affine jump diffusion processes. *Operations Research*, *54*(2), 217–231. https://doi.org/10.1287/opre.1050.0247
- Glasserman, P. (2003). *Monte Carlo methods in financial engineering*. Springer. https://doi.org/10.1007/978-0-387-21617-1
- López de Prado, M. (2018). *Advances in financial machine learning*. John Wiley & Sons.
- Markowitz, H. (1952). Portfolio selection. *The Journal of Finance*, *7*(1), 77–91. https://doi.org/10.2307/2975974
- Welford, B. P. (1962). Note on a method for calculating corrected sums of squares and products. *Technometrics*, *4*(3), 419–420. https://doi.org/10.1080/00401706.1962.10490022
