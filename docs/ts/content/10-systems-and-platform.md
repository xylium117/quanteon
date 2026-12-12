# Chapter 10 — Systems Architecture: AST/JIT, SIMD, Zero-Copy Memory, GPU, WASM & Web Studio

Beyond statistical algorithms, high-throughput simulation demands low-overhead expression evaluation, deterministic dependency scheduling, zero-allocation typed-array memory layouts, lock-free concurrency, and transparent hardware capability detection. This chapter documents the systems architecture across `@quanteon/core`, `@quanteon/gpu`, `@quanteon/wasm`, and `@quanteon/app`.

```mermaid
flowchart TB
    subgraph CoreSys["@quanteon/core Systems Layer"]
        AST["expression/parser.ts\nRecursive-Descent + Kahn DAG"] --> JIT["jit/expressionJIT.ts\nTiered Evaluator: AST -> JS -> WASM Spec"]
        SIMD["simd/simd.ts\nTyped-Array Vector Kernels"]
        MEM["memory/zeroCopy.ts\nFloat64ArrayPool & Lock-Free Atomics RingBuffer"]
        POOL["distributed/workerPool.ts\nWork-Stealing Web Worker Pool"]
    end

    subgraph Bridges["Hardware Bridges (With Active CPU Fallbacks)"]
        GPU["@quanteon/gpu\nWGSL Reference Shaders + Exact CPUExecutor"]
        WASM["@quanteon/wasm\nOptional WASM SIMD128 Linear-Memory ABI"]
    end

    subgraph Studio["@quanteon/app Browser Workbench"]
        CTX["context/SimulationContext.tsx"]
        PAGES["14 Interactive Pages\n9 Core Studio + 5 Quant Engines"]
        UI["GlassPrimitives, LatexFormulaBuilder & PageGuideModal"]
    end

    CoreSys --> Studio
    GPU --> Studio
    WASM -.-> SIMD
```

---

## 1. Safe Expression Engine & Kahn Topological DAG (`src/expression/parser.ts`)

User-defined formulas in Simulation Studio never invoke JavaScript `eval()` directly on unparsed strings. Instead:

1. **Lexical Analysis & Recursive-Descent Parsing (`tokenize`, `Parser`)**: Compiles infix expressions into an immutable Abstract Syntax Tree (`ExpressionNode`) respecting operator precedence (exponentiation `^` right-associative $>$ unary $\pm$ $>$ `*`, `/` $>$ `+`, `-`).
2. **Numerical Safety Guards (`BUILTIN_FUNCTIONS`)**:
   - `exp(x)` clamps exponents to $[-700, 700]$ prior to `Math.exp`, preventing catastrophic `Infinity` overflows inside extreme logistic or payoff formulas while remaining exact on double-precision ranges.
   - Piecewise indicator and conditional primitives `step(x)` ($\mathbf{1}_{\{x \ge 0\}}$) and `ifelse(cond, a, b)` allow exact non-smooth discontinuities without numerical smoothing distortion.
   - Invalid domains (`sqrt(x)` for $x < 0$, division by zero, `log(x)` for $x \le 0$) raise structured `ExpressionEvaluationError`.
3. **Topological Dependency Resolution (`solveExpressionOrder`)**: Implements **Kahn's (1962) $\mathcal{O}(V + E)$ topological sort** over formula symbol references, evaluating intermediate expressions strictly before downstream equations and flagging cyclic dependencies with diagnostic errors before simulation starts.

---

## 2. Tiered JIT Compilation (`src/jit/expressionJIT.ts`, `jitIntegration.ts`)

Interpreting deeply nested AST nodes via recursive switch dispatch incurs branch and call-frame overhead across $10^5$ Monte Carlo iterations. `JITEvaluator` implements a three-tier adaptive compilation pipeline keyed by structural AST hashes (`hashExpression`):

1. **Tier 1 (`"interpreter"`)**: Cold path executing direct tree-walking `evaluateNode` immediately at zero compile cost.
2. **Tier 2 (`"optimized-js"`)**: After exceeding `warmThreshold` invocations, lowers the AST into specialized, flat JavaScript arithmetical expressions cached by structural hash.
3. **Tier 3 (`"wasm"`)**: Interface slot when `enableWASM` is enabled and threshold `hotThreshold` is reached.

---

## 3. SIMD Vectorization & Zero-Copy Memory Architecture (`src/simd/`, `src/memory/`)

### 3.1 Pure-TypeScript Vector Kernels (`src/simd/simd.ts`)

Provides chunked 2-wide unrolled kernels (`f64x2Add`, `f64x2Mul`, `f64x2Sqrt`, `f64x2Log`, `f64x2Exp`, `simdDot`, `simdMatVecMul`, `simdQuadraticForm`, `simdWelfordBatch`, `uniformBatch`, `normalBatch`) operating cleanly on contiguous `Float64Array` buffers via `ScalarBackend`, automatically upgrading if an optional WASM SIMD instance is registered.

### 3.2 Zero-Copy `SharedArrayBuffer`, `Float64ArrayPool` & Lock-Free `RingBuffer` (`src/memory/zeroCopy.ts`)

- **Size-Classed `Float64ArrayPool`**: Rounds buffer requests to powers of two and pools released typed arrays, zeroing views before reuse to eliminate garbage-collection pauses in tight simulation loops.
- **Lock-Free Cross-Worker `RingBuffer`**: Uses single-producer/single-consumer atomic head and tail indices via JavaScript `Atomics.load` / `Atomics.store` / `Atomics.wait` over `SharedArrayBuffer` (enabled when browser hosts serve `COOP`/`COEP` headers; verified via `detectSharedMemorySupport()`).
- **Binary Header Framing (`SimulationBatchLayout`)**: Encodes iteration counters, output widths, and timestamps into structured shared headers (`writeSimulationBatchHeader`, `readSimulationBatchHeader`) for zero-serialization worker transfer.

### 3.3 Distributed Work-Stealing Pool (`src/distributed/workerPool.ts`)

`WorkerPool` distributes independent Monte Carlo seed batches across browser Web Workers using dynamic task stealing, online accumulator merging (combining Welford means and central sums $M_2, M_3, M_4$ identically across shards), and checkpointing. *Multi-node networked cluster coordination across separate machines is explicitly noted in source comments as a planned future extension.*

---

## 4. Hardware Bridges: Honest Implementation Status (`@quanteon/gpu`, `@quanteon/wasm`)

> **Implementation Truth & Verification Audit**: Both `@quanteon/gpu` and `@quanteon/wasm` implement clean orchestration interfaces and reference low-level artifacts, while actively executing via verified pure-TypeScript CPU paths in current builds.

### 4.1 `@quanteon/gpu` (`packages/gpu/src/`)

- **`webgpu.ts`**: Probes `navigator.gpu`, acquires high-performance adapters/devices, manages `BufferPool`, `ComputePipelineCache`, and timestamp query `GPUTimer`.
- **WGSL Shader Sources**: `rng.shader.wgsl`, `pathgen.shader.wgsl`, and `reduce.shader.wgsl` reside in `packages/gpu/src/` as reference shader kernels (`pathgen.shader.wgsl` notably contains 64-bit integer syntax `u64` that requires preprocessing for strict WebGPU spec compliance).
- **`gpuExecutor.ts` Runtime Behavior**: `WebGPUExecutor` checks whether bundled shader strings contain valid `@compute` entry points and automatically delegates to **`CPUExecutor`** when shaders are unbundled or WebGPU is absent. `CPUExecutor` executes exact discrete GBM log-steps, Euler–Maruyama Heston stochastic volatility (full truncation $\max(v_t, 0)$) over seeded Mulberry32 + Box–Muller draws in `Float32Array`, and parallel Welford reductions. `calculateDispatch(nPaths, workgroupSize)` computes workgroup grid counts cleanly for UI telemetry.

### 4.2 `@quanteon/wasm` (`packages/wasm/src/`)

- **`simd-loader.ts`**: Defines the typed `WasmSimdModule` ABI (`f64x2_add`, `f64x2_mul`, `f64x2_sqrt`, `f64x2_fma`, `f64x2_hsum`, `box_muller_batch`, `welford_update`) and attempts asynchronous fetch/instantiation of `simd.wasm`.
- **Workspace Status**: The companion Rust WASM crate directory (`crates/simd`) is absent in the TypeScript repository (`npm run build:wasm` safely no-ops); consequently `@quanteon/core/simd` executes its verified JavaScript typed-array `ScalarBackend` seamlessly.

---

## 5. `@quanteon/app` Interactive Research Studio (`packages/app/src/`)

Following the retirement of the standalone `@quanteon/ui` library, `@quanteon/app` serves as the unified frontend application built on **Vite 8**, **React 19**, **Tailwind CSS v4**, **Recharts**, **Framer Motion**, and **KaTeX**. Global state (`SimulationProvider`, `useSimulation`) lives directly in `packages/app/src/context/SimulationContext.tsx`.

### Complete 14-Workbench Architecture

| Group | Workbench Label | Source Page | Primary Engine Bindings |
| :--- | :--- | :--- | :--- |
| **Core Studio** | Overview | `Overview.tsx` | Active model telemetry, convergence summary, quick-jump |
| **Core Studio** | Simulation Studio | `SimulationStudio.tsx` | `SimulationExecutor`, Custom Model & LaTeX Expression Builder, 60fps progress sync |
| **Core Studio** | Distributions | `DistributionExplorer.tsx` | All 18 continuous/discrete PDFs, CDFs, exact analytical moments |
| **Core Studio** | Probability Lab | `ProbabilityLab.tsx` | LLN, CLT, Random Walk, Monty Hall (overlay charts + auto CPU/WebGPU dispatch) |
| **Core Studio** | Risk Analysis | `RiskAnalysis.tsx` | VaR, CVaR, tail exceedance, scenario stress comparison |
| **Core Studio** | Sensitivity | `SensitivityAnalysis.tsx` | CRN OAT Tornado shocks, Pearson $r$, Spearman $\rho$, variance share |
| **Core Studio** | History | `ExperimentHistory.tsx` | Experiment persistence, JSON export, multi-run comparison modal |
| **Core Studio** | Docs | `Documentation.tsx` | Redirects to GitHub Pages scientific documentation portal (`https://xylium117.github.io/quanteon/`) |
| **Core Studio** | Settings | `Settings.tsx` | 5 glassmorphic colour themes, iteration/CI defaults, local cache reset |
| **Quant Engines** | Portfolio Optimizer | `PortfolioOptimizer.tsx` | Efficient Frontier, MV, MinVar, Max Sharpe, Risk Parity |
| **Quant Engines** | Backtesting | `BacktestLab.tsx` | Strategy replay, equity/drawdown curves, Almgren–Chriss execution schedule |
| **Quant Engines** | Market Stream *(Market Data Fabric)* | `MarketDataFabric.tsx` | 7 live/preview providers, GBM/Heston/Merton generators, `FeatureStore` VWAP & RSI(14) |
| **Quant Engines** | Research Lab | `ResearchLab.tsx` | Spectral rBergomi, Path Signatures/MMD, FNO/Neural SDE, SQA QUBO, Causal DML/DAG |
| **Quant Engines** | GPU & Compute | `ComputeAccelerator.tsx` | Workgroup dispatch, throughput benchmark, terminal Log-Normal distribution |

Every page also integrates the floating glass **Page Guide Modal** (`PageGuideModal.tsx`) directly from the top bar, rendering inline and display KaTeX equations, algorithmic process flows, theoretical foundations, and canonical Wikipedia references for the active workbench.

---

## References (APA 7th Edition)

- Herlihy, M., & Shavit, N. (2012). *The art of multiprocessor programming* (Rev. 1st ed.). Morgan Kaufmann. https://doi.org/10.1016/C2011-0-06993-4
- Kahn, A. B. (1962). Topological sorting of large networks. *Communications of the ACM*, *5*(11), 558–562. https://doi.org/10.1145/368996.369025
- Knuth, D. E. (1997). *The art of computer programming, Volume 1: Fundamental algorithms* (3rd ed.). Addison-Wesley.
- World Wide Web Consortium (W3C). (2024). *WebGPU specification*. https://www.w3.org/TR/webgpu/
- World Wide Web Consortium (W3C). (2022). *WebAssembly core specification (Version 2.0, including fixed-width SIMD)*. https://webassembly.github.io/spec/core/
