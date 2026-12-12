# Quanteon `@quanteon/*` System Architecture

Quanteon is a production-grade, multi-tier quantitative finance and stochastic simulation ecosystem built across **TypeScript**, **WebGPU (WGSL)**, **WebAssembly (WASM SIMD)**, and **Rust**.

## Monorepo Architecture & Dependency Graph

```mermaid
flowchart TB
    subgraph DataLayer["Data Fabric (@quanteon/data)"]
        P[7 Providers: Yahoo, Binance, Coinbase, AV, Polygon, TwelveData, Mock]
        U[MarketDataUnifier & RawNormalizers]
        C[MicrostructureCleaner: Brownlees-Gallo & Lee-Ready]
        A[AlternativeDataFusion: Bitemporal PIT]
        F[FeatureStore & SyntheticDataGenerator]
        S[Storage: Memory / Parquet / DuckDB]
        P --> U --> C --> F
        A --> F
        C --> S
    end

    subgraph CoreLayer["Core Simulation & Quantitative Engine (@quanteon/core)"]
        RNG[Xoshiro256** & QMC Sobol/Halton/Faure]
        VR[Variance Reduction & Adaptive SPRT]
        EX[Exact Sampling & Differentiable MC / AAD]
        PORT[Portfolio Optimization: Classical, Robust, HRP, Deep, MPC, Premia]
        ADV[Advanced Research: Rough Vol, Signatures, FNO, SQA, Causal]
        PERF[SIMD, Zero-Copy SAB, JIT Compiler, Worker Pool]
        RNG --> VR --> EX
        PERF --> EX
        EX --> PORT
        EX --> ADV
    end

    subgraph ComputeLayer["Hardware Acceleration"]
        GPU["@quanteon/gpu (WebGPU WGSL Shaders)"]
        WASM["@quanteon/wasm (WASM SIMD Loader)"]
    end

    subgraph ExecLayer["Execution & Visualization"]
        BT["@quanteon/backtest (Binary-Heap DES, L2 Book, Multi-Venue)"]
        UI["@quanteon/ui (React Charts & Experiments)"]
        APP["@quanteon/app (Simulation Studio Web App)"]
    end

    DataLayer --> BT
    CoreLayer --> BT
    GPU --> CoreLayer
    WASM --> CoreLayer
    CoreLayer --> UI --> APP
    BT --> APP
```

## Workspace Packages

| Package | Path | Primary Responsibility |
| --- | --- | --- |
| `@quanteon/core` | `packages/core` | Stochastic simulation, variance reduction, QMC, AAD/Greeks, portfolio optimization, advanced research methods, risk & sensitivity, JIT, SIMD, zero-copy memory |
| `@quanteon/backtest` | `packages/backtest` | Deterministic $O(N \log N)$ event-driven backtesting, L2 order book, fill models, Almgren-Chriss/square-root/transient costs, per-venue calibration, multi-venue SOR, CPCV |
| `@quanteon/data` | `packages/data` | Multi-source market data unification, 7 providers, Brownlees-Gallo & Lee-Ready cleaning, bitemporal alt-data fusion, synthetic generators, PIT feature store, Memory/Parquet/DuckDB |
| `@quanteon/gpu` | `packages/gpu` | WebGPU compute shaders (`rng.shader.wgsl`, `pathgen.shader.wgsl`, `reduce.shader.wgsl`) with automatic CPU fallback |
| `@quanteon/wasm` | `packages/wasm` | WebAssembly SIMD acceleration loader (`simd-loader.ts`) |
| `@quanteon/ui` | `packages/ui` | Reusable scientific chart components (Histogram, Density, CDF, Q-Q, Convergence, Tornado, BoxPlot, Scatter) and experiment management UI |
| `@quanteon/app` | `packages/app` | Full interactive web application (Simulation Studio, Distribution Explorer, Probability Lab, Risk Analysis, Sensitivity Analysis) |

## Performance & Convergence Targets

| Domain | Algorithmic Complexity / Rate | Target |
| --- | --- | --- |
| Plain Monte Carlo | $O(N^{-1/2})$ | Baseline |
| Quasi-Monte Carlo (Sobol + Owen Scrambling) | $O(N^{-1} (\log N)^d)$ | $\ge 10\times$ variance reduction |
| Spectral-Markovian Rough Bergomi | $O(M \cdot N)$ vs $O(N^2)$ Volterra | $M \approx 8\text{--}12$ lift factors |
| Event-Driven Backtest Queue | $O(N \log N)$ binary min-heap | $< 100\text{ ms}$ for $10^6$ events |
| Adjoint Algorithmic Differentiation (AAD) | $O(1)$ backward pass w.r.t. parameter count $p$ | $< 10^{-6}$ relative error vs FD |

## Rust Companion Workspace

The TypeScript packages mirror and interoperate with the Rust workspace crates hosted on this same GitHub Pages portal:
- `quantcore` — Core mathematical primitives and statistics
- `qdata` — Async market data ingestion
- `qallocation` — Pure-Rust portfolio optimization, robust/HRP/deep/MPC/risk-premia & Greeks
- `qexec` — Event-driven execution engine
- `qalibrate` — Stochastic model calibration
- `qvizz` — High-performance chart rendering
