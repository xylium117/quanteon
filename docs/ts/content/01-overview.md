# Chapter 1 — System Architecture & Computational Philosophy

Quanteon is a multi-tier quantitative finance, stochastic simulation, and computational statistics platform spanning a pure-TypeScript npm monorepo (`@quanteon/*`) and a companion Rust workspace (`quantcore`, `qdata`, `qallocation`, `qexec`, `qalibrate`, `qvizz`). This chapter establishes the architectural topology, package boundaries, numerical conventions, error-handling invariants, and asymptotic complexity targets governing the TypeScript ecosystem.

---

## 1. Computational Philosophy & Design Invariants

Every numerical subsystem in `@quanteon/*` is governed by five non-negotiable engineering invariants:

1. **Zero Native Build Dependencies in TypeScript**: All mathematical solvers, convex optimizers, linear algebra routines, Parquet framing, and embedded SQL OLAP queries execute in pure TypeScript over IEEE-754 `Float64Array` / `Float32Array` buffers. This guarantees deterministic cross-platform execution across Linux, macOS, Windows, Node.js, and modern browsers without C/C++ native bindings.
2. **Bit-Exact Seeded Determinism**: Stochastic engines accept explicit integer or string seeds mapped into deterministic pseudo-random number generators (`Xoshiro128**` in `@quanteon/core`, `SeededPRNG` in `@quanteon/data`, `Mulberry32` in `@quanteon/gpu` CPU kernels). Given identical inputs and seeds, simulations and backtests are reproducible.
3. **Strict Causal Point-in-Time (PIT) Integrity**: Across `@quanteon/data` and `@quanteon/backtest`, bitemporal timestamps (`eventTime` vs. `asOfTime`), trailing feature windows, binary min-heap event ordering, and Purged/Combinatorial Cross-Validation strictly eliminate look-ahead bias.
4. **Numerical Stability by Construction**: Moment accumulators employ Terriberry–Pébay centered recurrences; log-probabilities and log-Gamma evaluations avoid underflow/overflow; `exp(x)` in user expressions clamps arguments to $[-700, 700]$; and simplex projections preserve $\sum_i w_i = 1$ within machine epsilon $\varepsilon_{\text{mach}} \approx 2.22 \times 10^{-16}$.
5. **Graceful Hardware Degradation**: Optional WebGPU (`@quanteon/gpu`) and WebAssembly SIMD (`@quanteon/wasm`) bridges probe host capabilities at runtime and fall back seamlessly to verified pure-TypeScript typed-array implementations.

---

## 2. Monorepo Topology & Dependency Graph

Following the consolidation of UI concerns into `@quanteon/app`, the active npm workspace comprises **six packages** organized into four architectural tiers:

```mermaid
flowchart TB
    subgraph Tier1["Tier 1 — Mathematical & Data Foundations"]
        CORE["@quanteon/core\nPRNG, 22 Distributions, QMC, SDEs, AAD,\nRisk, Sensitivity, 6-Tier Portfolio, Advanced Research,\nAST/JIT, SIMD, Zero-Copy SAB, WorkerPool, ClusterCoordinator"]
        DATA["@quanteon/data\n7 Providers, Unifier, Brownlees-Gallo & Lee-Ready,\nBitemporal Alt-Data, Synthetic SDEs/Hawkes,\nPIT FeatureStore, Memory/Parquet/DuckDB"]
    end

    subgraph Tier2["Tier 2 — Hardware Acceleration Bridges"]
        GPU["@quanteon/gpu\nWebGPU Dispatch Planner, WGSL Reference Shaders,\nVectorized CPUExecutor GBM/Heston Fallback"]
        WASM["@quanteon/wasm\nWASM SIMD128 Loader & Linear-Memory ABI\n(Optional Binary; Pure-TS SIMD Fallback)"]
    end

    subgraph Tier3["Tier 3 — Execution & Strategy Simulation"]
        BT["@quanteon/backtest\nO(log N) Min-Heap DES, L2 FIFO OrderBook,\nFillModel, Almgren-Chriss/Square-Root/Transient,\nOLS Venue Calibration, Multi-Venue SOR, CPCV"]
    end

    subgraph Tier4["Tier 4 — Interactive Research Workbench"]
        APP["@quanteon/app\nVite + React 19 + KaTeX + Recharts\n14 Workbenches (9 Core Studio + 5 Quant Engines)\nSimulationContext & Floating Glass UI"]
    end

    CORE --> BT
    CORE --> GPU
    WASM -.-> CORE
    CORE --> APP
    DATA --> APP
    BT --> APP
    GPU --> APP
    DATA -.-> BT
```

### Active Workspace Package Inventory

| Package | Workspace Path | Public Role | Runtime Dependencies | Test Coverage (`vitest`) |
| :--- | :--- | :--- | :--- | :--- |
| `@quanteon/core` | `packages/core` | Pure-TS mathematical kernel: simulation, distributions, QMC, AAD, risk, sensitivity, portfolio, frontier research, JIT/SIMD/SAB | `idb`, `zustand` (zero native deps) | 14 test suites (238 tests) |
| `@quanteon/backtest` | `packages/backtest` | Event-driven backtester, L2 LOB, transaction cost models, venue calibration, multi-venue SOR, walk-forward & CPCV | None (standalone) | 2 test suites (20 tests) |
| `@quanteon/data` | `packages/data` | Market data providers, unification, microstructure cleaning, bitemporal fusion, synthetic SDEs, FeatureStore, storage | None (Node `fs/promises` for file storage) | 2 test suites (20 tests) |
| `@quanteon/gpu` | `packages/gpu` | WebGPU buffer/pipeline manager, reference WGSL shaders, exact `CPUExecutor` path generator & statistics reducer | `@quanteon/core` | 2 test suites (10 tests) |
| `@quanteon/wasm` | `packages/wasm` | WebAssembly SIMD128 runtime detector & module loader (`simd-loader.ts`) | None (optional `.wasm`) | Build/typecheck verified |
| `@quanteon/app` | `packages/app` | Browser-based quantitative research studio (14 interactive pages, custom LaTeX model builder, per-page guide modal) | `@quanteon/{core,backtest,data,gpu}`, `react`, `recharts`, `katex`, `framer-motion` | Vite production bundle + `tsc -b` |

---

## 3. Numerical Conventions & Floating-Point Standards

All computations operate in IEEE-754 double-precision (`binary64`, 53-bit significand, machine epsilon $\varepsilon = 2^{-52} \approx 2.2204 \times 10^{-16}$, dynamic range $\approx [2.2 \times 10^{-308}, 1.8 \times 10^{308}]$) except where explicitly specified:

- **Typed-Array Precision Policy**: `@quanteon/core` uses `Float64Array` for covariance matrices, Cholesky/eigen decompositions, AAD tapes, QMC sequences, and portfolio solvers. `@quanteon/gpu` uses `Float32Array` (`binary32`, 24-bit significand) to match WebGPU WGSL `f32` storage buffers.
- **Annualization Conventions**: Daily trading horizons assume $252$ trading days per year ($\Delta t = 1/252$, annualized volatility $\sigma_{\text{ann}} = \sqrt{252}\,\sigma_{\text{daily}}$). Continuous compounding uses $\ln(S_t / S_{t-1})$.
- **Sign Conventions for Risk**: Depending on context, `@quanteon/core/risk` distinguishes **outcome distributions** $Y$ (where lower quantiles $Q_{1-\alpha}(Y)$ represent worst outcomes) from **loss distributions** $L = -Y$ (where upper quantiles $Q_\alpha(L)$ represent worst losses). Every equation in Chapter 5 states its convention explicitly.
- **Validation & Error Handling**: Invalid distribution parameters throw or return structured error diagnostics via `validateDistributionParameters`; malformed expressions throw `ExpressionParseError`; non-finite runtime evaluations throw `ExpressionEvaluationError`; cyclic variable graphs are caught before execution by `solveExpressionOrder`.

---

## 4. Algorithmic Complexity & Convergence Targets

| Domain | Algorithm / Data Structure | Asymptotic Rate / Complexity | Implementation Module |
| :--- | :--- | :--- | :--- |
| Plain IID Monte Carlo | `Xoshiro128**` + AST/JIT | Error $\mathcal{O}(N^{-1/2})$ | `@quanteon/core/engine` |
| Quasi-Monte Carlo | Sobol + Owen Scrambling | Error $\mathcal{O}(N^{-1}(\log N)^d)$ to $\mathcal{O}(N^{-3/2+\varepsilon})$ | `@quanteon/core/sampling` |
| Online Moments (Orders 1–4) | Terriberry–Pébay Recurrence | $\mathcal{O}(N)$ time, $\mathcal{O}(1)$ moment state | `@quanteon/core/statistics` |
| Reverse-Mode AAD Greeks | Tape-based Adjoint Sweep | $\mathcal{O}(1)$ backward cost w.r.t. parameter count $p$ | `@quanteon/core/engine` |
| Spectral-Markovian rBergomi | $M$-Factor Laplace OU Lift | $\mathcal{O}(M \cdot N)$ vs. $\mathcal{O}(N^2)$ Volterra | `@quanteon/core/advanced` |
| Matrix Product State (MPS) | Rank-$r$ Tensor-Train Contraction | $\mathcal{O}(d \cdot r^2)$ vs. $\mathcal{O}(n^d)$ | `@quanteon/core/advanced` |
| Discrete-Event Queue | Binary Min-Heap (`EventEngine`) | $\mathcal{O}(\log N)$ push/pop; $\mathcal{O}(N \log N)$ replay | `@quanteon/backtest` |
| PIT Feature Retrieval | Binary Search on Sorted Timestamps | $\mathcal{O}(\log T)$ per lookup | `@quanteon/data` |

---

## 5. Interoperability with Companion Rust Workspace

The TypeScript monorepo mirrors the architectural boundaries of Quanteon's six Rust crates hosted on the same GitHub Pages portal:

| Rust Crate | TypeScript Counterpart | Shared Mathematical Scope |
| :--- | :--- | :--- |
| `quantcore` | `@quanteon/core` | Statistics, distributions, KS/hypothesis tests, numerical primitives |
| `qallocation` | `@quanteon/core/portfolio` | Pure-language convex/robust/HRP/deep/MPC/risk-premia solvers & Greeks (OSQP-free) |
| `qdata` | `@quanteon/data` | Multi-provider market ingestion, cleaning, Parquet & DuckDB storage |
| `qexec` | `@quanteon/backtest` | Event-driven execution, order book matching, impact models |
| `qalibrate` | `@quanteon/core/engine` & `advanced` | Stochastic model calibration & implied volatility surfaces |
| `qvizz` | `@quanteon/app` | Scientific charting and visual diagnostics |

---

## References (APA 7th Edition)

- Higham, N. J. (2002). *Accuracy and stability of numerical algorithms* (2nd ed.). Society for Industrial and Applied Mathematics. https://doi.org/10.1137/1.9780898718027
- IEEE. (2019). *IEEE standard for floating-point arithmetic (IEEE Std 754-2019)*. IEEE. https://doi.org/10.1109/IEEESTD.2019.8766229
- Kahn, A. B. (1962). Topological sorting of large networks. *Communications of the ACM*, *5*(11), 558–562. https://doi.org/10.1145/368996.369025
- Knuth, D. E. (1997). *The art of computer programming, Volume 2: Seminumerical algorithms* (3rd ed.). Addison-Wesley.
- Welford, B. P. (1962). Note on a method for calculating corrected sums of squares and products. *Technometrics*, *4*(3), 419–420. https://doi.org/10.1080/00401706.1962.10490022
