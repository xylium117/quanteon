# QUANTEON — System Architecture

Quanteon is a dual-stack quantitative computing, stochastic simulation, portfolio optimization, and backtesting platform built across a Rust Cargo workspace and a TypeScript npm workspace. This document describes the system's modular structure, crate and package responsibilities, data flow, execution model, and architectural trade-offs.

---

## Table of Contents

1. [Introduction](#1-introduction)
2. [Architectural Overview](#2-architectural-overview)
3. [Workspace Organization](#3-workspace-organization)
4. [Core Engine Architecture](#4-core-engine-architecture)
5. [Data Flow Architecture](#5-data-flow-architecture)
6. [Computational Execution Model](#6-computational-execution-model)
7. [Inter-Crate & Inter-Package Communication](#7-inter-crate--inter-package-communication)
8. [API and Interface Architecture](#8-api-and-interface-architecture)
9. [Error Handling and Reliability](#9-error-handling-and-reliability)
10. [Configuration and Initialization](#10-configuration-and-initialization)
11. [Storage and Persistence Architecture](#11-storage-and-persistence-architecture)
12. [Testing and Validation Architecture](#12-testing-and-validation-architecture)
13. [Performance Architecture](#13-performance-architecture)
14. [Security and Trust Boundaries](#14-security-and-trust-boundaries)
15. [Architectural Decisions](#15-architectural-decisions)
16. [Extensibility and Future Development](#16-extensibility-and-future-development)
17. [Known Limitations and Architectural Debt](#17-known-limitations-and-architectural-debt)

---

## 1. Introduction

Quanteon is a dual-stack quantitative computing, stochastic simulation, portfolio optimization, and backtesting platform. Its architecture separates **systems-level numerical computing in Rust** (compiled to native binaries, libraries, and CLI tools) from **interactive browser/Node.js quantitative research in TypeScript** (backed by Web Workers, WebGPU compute shaders, and an interactive React laboratory).

### Architectural Philosophy & Engineering Principles

1. **Strict Layering & Acyclic Dependencies**: Both the Rust Cargo workspace and the TypeScript npm workspace enforce directed acyclic dependency graphs. Foundational mathematical primitives (`quantcore` in Rust, `@quanteon/core` in TypeScript) have zero upward dependencies on data ingestion, portfolio optimization, execution, or UI layers.
2. **Deterministic Reproducibility**: Stochastic workloads—Monte Carlo simulations, quasi-Monte Carlo sequences, and event-driven backtests—are designed around explicit seedable PRNGs (`xoshiro128**`, `PCG64`, `SplitMix32`/`SplitMix64`, `Philox`, `ChaCha`) and deterministic event ordering.
3. **Pure-Rust Numerical Independence**: Following the removal of external C/C++ solver bindings (such as `osqp`) in `qallocation` and `qdata`, the Rust numerical stack relies on pure-Rust linear algebra and optimization implementations to guarantee cross-platform builds (including Windows) without native CMake/C++ toolchain friction.
4. **Separation of Concerns**:
   - **Mathematical foundations, proofs, and derivations** live in the [Quanteon Wiki](./docs/ts/content/01-overview.md).
   - **Project onboarding and quick-start guides** live in [README.md](./README.md).
   - **System structure, data flow, and engineering contracts** live in this `ARCHITECTURE.md`.

---

## 2. Architectural Overview

Quanteon consists of two parallel, complementary workspaces sharing a unified domain model:

- **Rust Workspace (`Cargo.toml`)**: `quantcore`, `qdata`, `qallocation`, `qexec`, `qalibrate`, `qnt`, and `qvizz/*`.
- **TypeScript Workspace (`package.json`)**: `@quanteon/core`, `@quanteon/data`, `@quanteon/backtest`, `@quanteon/gpu`, `@quanteon/wasm`, and `@quanteon/app`.

### System Architecture Diagram

```mermaid
flowchart TB
    subgraph TS["TypeScript Workspace (packages/*)"]
        APP["@quanteon/app<br/>React + Vite UI"]
        BT_TS["@quanteon/backtest<br/>Event Engine & OrderBook"]
        GPU_TS["@quanteon/gpu<br/>WebGPU WGSL Kernels"]
        DATA_TS["@quanteon/data<br/>Providers & Feature Store"]
        CORE_TS["@quanteon/core<br/>MC, Portfolio, Risk, SIMD"]
        WASM_TS["@quanteon/wasm<br/>WASM Loader Stub"]

        APP --> BT_TS
        APP --> GPU_TS
        APP --> DATA_TS
        APP --> CORE_TS
        BT_TS --> CORE_TS
        GPU_TS --> CORE_TS
    end

    subgraph RS["Rust Workspace (Cargo.toml)"]
        QNT["qnt<br/>CLI & TUI"]
        QAL["qalibrate<br/>MLE & Bayesian Calibration"]
        QEX["qexec<br/>Backtesting Engine"]
        QALC["qallocation<br/>Portfolio Optimization"]
        QDAT["qdata<br/>Market Data & Storage"]
        QCORE["quantcore<br/>Math, RNG, Stats, Compute"]
        QVIZZ["qvizz<br/>SVG & Plotly Visualization"]

        QNT --> QAL
        QNT --> QVIZZ
        QNT -.-> QCORE
        QNT -.-> QDAT
        QNT -.-> QALC
        QNT -.-> QEX

        QAL --> QCORE
        QAL -.-> QDAT
        QAL -.-> QALC
        QAL -.-> QEX
        QAL -.-> QVIZZ

        QEX --> QCORE
        QEX --> QDAT
        QEX --> QALC

        QALC --> QCORE
        QALC --> QDAT

        QDAT --> QCORE
    end
```

*Solid arrows denote required dependencies; dashed arrows denote optional/feature-gated dependencies.*

**Explanation**: In both stacks, a single mathematical core (`quantcore` / `@quanteon/core`) sits at the base. Data ingestion (`qdata` / `@quanteon/data`), portfolio allocation (`qallocation` / `@quanteon/core/portfolio`), and backtesting (`qexec` / `@quanteon/backtest`) compose upward. `qnt` serves as the Rust CLI/TUI orchestrator, while `@quanteon/app` serves as the browser-based interactive workbench.

---

## 3. Workspace Organization

### 3.1 Rust Cargo Workspace (`Cargo.toml`)

| Crate | Path | Primary Responsibility | Internal Dependencies |
|---|---|---|---|
| `quantcore` | `quantcore/` | Core mathematical engine: RNG, distributions, statistics, compute kernels | None |
| `qdata` | `qdata/` | Market data ingestion, validation, unification, and storage backends | `quantcore` |
| `qallocation` | `qallocation/` | Portfolio optimization, risk premia, Greeks, solvers, deep/robust/graph allocation | `quantcore`, `qdata` |
| `qexec` | `qexec/` | Event-driven backtesting engine, execution models, strategy traits, analytics | `quantcore`, `qdata`, `qallocation` |
| `qalibrate` | `qalibrate/` | Model calibration, MLE/Bayesian estimators, diagnostics, optimization | `quantcore`, optional `qdata`, `qallocation`, `qexec`, `qvizz` |
| `qnt` | `qnt/` | Unified CLI, TUI (`ratatui`), batch runner, experiment/report orchestration | `qvizz`, `qalibrate`, optional `quantcore`, `qdata`, `qallocation`, `qexec` |
| `qvizz` | `qvizz/crates/qvizz/` | Publication-grade SVG and Plotly chart rendering | None (workspace-local) |

### 3.2 TypeScript npm Workspace (`package.json`)

| Package | Path | Primary Responsibility | Internal Dependencies |
|---|---|---|---|
| `@quanteon/core` | `packages/core/` | Distributions, RNG, sampling, MC executor, expression parser, risk, sensitivity, portfolio, SIMD/JIT | None |
| `@quanteon/data` | `packages/data/` | Market data providers, cleaning, unification, synthetic generators, feature store, IndexedDB/memory storage | None |
| `@quanteon/backtest` | `packages/backtest/` | Binary min-heap event engine, order book, fill/cost models, multi-venue router, walk-forward/purged K-fold | `@quanteon/core` |
| `@quanteon/gpu` | `packages/gpu/` | WebGPU device lifecycle, WGSL compute shaders (`rng`, `pathgen`, `reduce`), CPU fallback executor | `@quanteon/core` |
| `@quanteon/wasm` | `packages/wasm/` | WebAssembly SIMD loader interface | None |
| `@quanteon/app` | `packages/app/` | React 19 + Vite + Tailwind glassmorphic research workbench | `@quanteon/core`, `@quanteon/data`, `@quanteon/backtest`, `@quanteon/gpu` |

---

## 4. Core Engine Architecture

### 4.1 Rust Core (`quantcore/src/`)

`quantcore` exposes four primary modules in `quantcore/src/lib.rs`:

- **`rng/`**: Deterministic, seedable pseudo-random number generators and quasi-random low-discrepancy sequences.
- **`distributions/`**: Continuous and discrete probability distributions with PDF, CDF, quantile (inverse CDF), moments, and sampling traits.
- **`stats/`**: Descriptive statistics, online accumulators, hypothesis tests (e.g., Kolmogorov-Smirnov), and dependence measures.
- **`compute/`**: Numerical kernels, parallelized execution primitives (feature-gated via `rayon`), and vectorizable array operations.
- **`baselines/` & `experimental/`**: Reference textbook methods (`thomas`, `heston_ft`, `crank_nicolson`) are quarantined under `baselines/`, while research algorithms (`hbpi`, `gem_cn`, `msoe_mlmc`, `sig_sde`, `cheb_tt_pde`, `aad_vibrato`) live under `experimental/`. Portfolio equivalents (`sclhr`, `wasserstein_dro`) mirror the same layout in `qallocation/src/` and `packages/core/src/`. See [docs/EXPERIMENTAL_ALGORITHMS.md](./docs/EXPERIMENTAL_ALGORITHMS.md).

### 4.2 TypeScript Core (`packages/core/src/`)

`@quanteon/core` mirrors and extends `quantcore` for browser and Node.js environments:

- **`distributions/`**: Continuous and discrete distribution registry, parameter validation, and special math functions (`gamma`, `beta`, `erf`).
- **`random/`**: `xoshiro128**` and `SplitMix32` PRNG implementations and seed management.
- **`sampling/`**: Monte Carlo, Latin Hypercube Sampling (LHS), Stratified, Antithetic Variates, Importance Sampling, and Sobol/Halton quasi-Monte Carlo.
- **`engine/`**: `SimulationExecutor` and `workerBridge.ts` for off-main-thread Web Worker execution.
- **`expression/`**: Recursive descent mathematical expression parser and AST evaluator.
- **`portfolio/`**: Mean-variance, Black-Litterman, Risk Parity, Hierarchical Risk Parity (HRP), Robust/DRO, Deep/Graph-based allocation, and Greeks.
- **`risk/` & `sensitivity/`**: VaR (historical, parametric, Cornish-Fisher), CVaR/Expected Shortfall, tail metrics, OAT/Tornado, and Sobol sensitivity indices.
- **`simd/` & `jit/`**: Typed-array vectorized kernels and expression compilation helpers.

---

## 5. Data Flow Architecture

Data enters Quanteon through provider adapters, passes through validation and unification, and is consumed by either storage backends or computational engines.

```mermaid
flowchart LR
    P["Providers<br/>(Yahoo, Binance, AlphaVantage, Synthetic)"] --> V["Validation & Cleaning<br/>(Outliers, Missing Bars, Splits)"]
    V --> U["Unification<br/>(Canonical OHLCV / Tick Schema)"]
    U --> S["Storage & Feature Store<br/>(Memory / IndexedDB / SQLite)"]
    U --> C["Compute & Allocation<br/>(quantcore / qallocation / @quanteon/core)"]
    C --> B["Backtesting<br/>(qexec / @quanteon/backtest)"]
    B --> R["Analytics & Visualization<br/>(qvizz / @quanteon/app)"]
```

**Explanation**: Raw market data from external APIs or synthetic generators is normalized into canonical bar/tick structures (`qdata/src/types.rs`, `packages/data/src/types.ts`). Validation filters NaN/negative prices and aligns timestamps before persisting to storage or streaming directly into portfolio optimizers and backtest engines.

---

## 6. Computational Execution Model

1. **Synchronous & Parallel Native Execution (Rust)**: `quantcore` and `qallocation` execute CPU-bound loops synchronously or across thread pools when the `rayon` feature is enabled.
2. **Asynchronous Web Worker Execution (TypeScript)**: `@quanteon/core` dispatches Monte Carlo batches to Web Workers (`packages/core/src/workers/`) via `workerBridge.ts` to keep the React UI responsive, streaming incremental progress updates.
3. **WebGPU Compute Pipeline (`@quanteon/gpu`)**: `GPUAcceleratedExecutor` initializes WebGPU (`webgpu.ts`), dispatches WGSL shaders (`rng.shader.wgsl`, `pathgen.shader.wgsl`, `reduce.shader.wgsl`), and falls back transparently to CPU execution when `navigator.gpu` is unavailable (e.g., Node.js CI or unsupported browsers).
4. **Event-Driven Backtesting (`qexec` / `@quanteon/backtest`)**: Both engines use priority-ordered event queues (binary min-heap in `packages/backtest/src/eventEngine.ts`) to process market data, signals, orders, and fills deterministically by `(timestamp, priority, sequence)`.

---

## 7. Inter-Crate & Inter-Package Communication

- **Shared Domain Types**: `quantcore` defines foundational numeric/statistical types; `qdata` defines market data types (`Bar`, `Quote`, `Series`); `qallocation` defines `Portfolio`, `Constraints`, and `OptimizationResult`.
- **Trait-Based Abstraction**: `qexec` defines strategy and execution traits decoupled from concrete data providers; `qalibrate` defines `Estimator` and `Model` traits.
- **No Circular Dependencies**: Dependency direction strictly flows downward toward `quantcore` (Rust) and `@quanteon/core` (TypeScript).

---

## 8. API and Interface Architecture

- **Rust Library APIs**: Exposed via `lib.rs` in `quantcore`, `qdata`, `qallocation`, `qexec`, `qalibrate`, and `qvizz`.
- **CLI & TUI (`qnt`)**: Built with `clap` and `ratatui` (`qnt/src/cli/`, `qnt/src/tui/`), supporting batch experiments, calibration, and report generation.
- **TypeScript SDKs**: ESM/TypeScript exports from `packages/*/src/index.ts`.
- **Web Application (`@quanteon/app`)**: Single-page React application with Probability Lab, Simulation Studio, Portfolio Optimizer, Market Data Fabric, and Backtesting Studio.

---

## 9. Error Handling and Reliability

- **Rust**: Structured `Result<T, E>` error enums per crate (e.g., `qdata/src/error.rs`, `qalibrate/src/error.rs`) with explicit validation boundaries for matrix dimensions, non-positive-definite covariances, and invalid distribution parameters.
- **TypeScript**: Explicit runtime parameter validation in distribution registries and expression parsers, plus `ErrorBoundary` components in `@quanteon/app` and automatic CPU fallback in `@quanteon/gpu`.

---

## 10. Configuration and Initialization

- **Rust**: Feature flags in `Cargo.toml` control optional capabilities (`serde`, `rayon`, `stats`, `storage-memory`, `provider-yahoo`, `mock`, `mle`, `bayesian`). `qnt` uses `figment` (`qnt/src/config/`) for layered configuration.
- **TypeScript**: Workspace scripts in root `package.json` (`typecheck`, `lint`, `test`, `build`). Environment variables (e.g., `ALPHA_VANTAGE_KEY` for live providers) are read at provider initialization.

---

## 11. Storage and Persistence Architecture

- **In-Memory**: Typed arrays (`Float64Array`) in TypeScript; `Vec<f64>` / `ndarray` in Rust; `storage-memory` in `qdata`.
- **Persistent**: `rusqlite` in `qnt` for local experiment/report persistence; `idb` (IndexedDB) in `@quanteon/data` (`packages/data/src/storage.ts`) for browser-side caching and feature store persistence.

---

## 12. Testing and Validation Architecture

- **Rust**: Unit and integration tests executed via `cargo nextest run --workspace --lib --bins` in CI (`.github/workflows/test.yml`).
- **TypeScript**: `vitest` unit and integration suites across `@quanteon/core` (128 tests), `@quanteon/data` (10 tests), `@quanteon/backtest` (10 tests), and `@quanteon/gpu` (5 tests), orchestrated via `.github/workflows/typescript.yml` (`typecheck` -> `lint` -> `test` -> `build`).

---

## 13. Performance Architecture

- **Parallelism**: `rayon` data-parallel iterators in Rust; Web Workers in TypeScript.
- **Vectorization & GPU**: Typed-array SIMD-friendly loops in `packages/core/src/simd/` and WGSL compute shaders in `packages/gpu/src/*.wgsl`.
- **Algorithmic Complexity**: $O(\log N)$ binary min-heap event scheduling in `@quanteon/backtest` (`eventEngine.ts`), online Welford variance accumulation (`accumulator.ts`) for $O(1)$ memory overhead.

---

## 14. Security and Trust Boundaries

- **Expression Evaluation**: `@quanteon/core/src/expression/parser.ts` uses a dedicated recursive-descent parser and AST evaluator rather than `eval()` or `new Function()`, preventing arbitrary code injection in user-defined simulation formulas.
- **API Keys**: External market data provider keys (e.g., `ALPHA_VANTAGE_KEY`) are injected via environment variables and never hardcoded in source.

---

## 15. Architectural Decisions

| Decision | Context | Rationale & Trade-offs |
|---|---|---|
| **Dual-Stack (Rust + TypeScript)** | Need both native systems performance and zero-install browser interactivity | Enables native CLI/research workflows alongside interactive WebGPU/React visualizations; trade-off is maintaining parallel implementations of core math. |
| **Pure-Rust Solvers in `qallocation`** | `osqp` C/C++ bindings caused Windows build failures | Removing `osqp` in favor of pure-Rust solvers guarantees portable builds across Windows, Linux, and macOS. |
| **WebGPU with CPU Fallback** | Browser GPU availability varies across devices and CI | `GPUAcceleratedExecutor` maximizes throughput on supported GPUs while remaining 100% testable in Node.js CI. |

---

## 16. Extensibility and Future Development

- **Adding Distributions**: Implement the distribution trait in `quantcore/src/distributions/` or register a `DistributionDefinition` in `packages/core/src/distributions/`.
- **Adding Data Providers**: Implement the provider interface in `qdata/src/providers/` or `packages/data/src/providers.ts`.
- **Adding Backtest Strategies**: Implement the strategy interface in `qexec/src/strategy/` or `packages/backtest/src/`.

---

## 17. Known Limitations and Architectural Debt

1. **`@quanteon/wasm` Stub**: `packages/wasm/` currently provides a loader interface (`simd-loader.ts`), while `crates/simd` is not present in the workspace; `build:wasm` is excluded from TypeScript CI.
2. **Duplicate Math Implementations**: Core distributions, RNGs, and portfolio optimizers are implemented independently in Rust (`quantcore`/`qallocation`) and TypeScript (`@quanteon/core`) until WASM bindings unify them.
3. **Legacy Root Files**: Root `src/`, `index.html`, and `vite.config.ts` coexist alongside `packages/app/` from the pre-monorepo layout.
