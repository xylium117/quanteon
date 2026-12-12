# Compute & Frontend Packages (`@quanteon/gpu`, `@quanteon/wasm`, `@quanteon/ui`, `@quanteon/app`)

Beyond the core quantitative and data libraries, Quanteon provides hardware-accelerated compute backends and an interactive scientific web studio.

## Hardware & UI Stack

```mermaid
flowchart TB
    subgraph Compute["Acceleration Layer"]
        GPU["@quanteon/gpu: WebGPU WGSL Compute Shaders"]
        WASM["@quanteon/wasm: Rust-to-WASM SIMD Bridge"]
        CPU["@quanteon/core: TypeScript Scalar / SIMD Fallback"]
    end

    subgraph Frontend["Presentation Layer"]
        UI["@quanteon/ui: Charts, Experiments, Layout"]
        APP["@quanteon/app: Simulation Studio & Risk Lab"]
    end

    GPU --> CPU
    WASM --> CPU
    CPU --> UI --> APP
```

---

## 1. `@quanteon/gpu` (`packages/gpu/src/`)

Provides GPU-accelerated Monte Carlo path generation and parallel statistical reductions via WebGPU compute shaders, with automatic graceful fallback to CPU when `navigator.gpu` is unavailable.

| File | Responsibility |
| --- | --- |
| `webgpu.ts` | Adapter/device initialization (`powerPreference: "high-performance"`), buffer lifecycle management, compute pipeline caching |
| `rng.shader.wgsl` | Parallel Xoshiro256\*\* / PCG WGSL compute shader generating independent random streams per GPU thread |
| `pathgen.shader.wgsl` | Persistent workgroup-size-256 kernel simulating GBM, Heston, and Rough Bergomi trajectories in parallel |
| `reduce.shader.wgsl` | Tree-based shared-memory parallel Welford reduction for mean, variance, min, and max across millions of paths |
| `gpuExecutor.ts` | High-level `GPUExecutor` dispatching $\lceil N / 256 \rceil$ workgroups and reading back staging buffers |

---

## 2. `@quanteon/wasm` (`packages/wasm/src/`)

| File | Responsibility |
| --- | --- |
| `simd-loader.ts` | Detects WebAssembly SIMD128 support at runtime, loads the compiled Rust/WASM binary, and exposes vectorized kernels to `@quanteon/core/simd` |
| `index.ts` | Public initialization and capability-detection exports |

---

## 3. `@quanteon/ui` (`packages/ui/src/`)

Reusable React component library tailored for quantitative finance diagnostics:

- **Charts (`components/charts/`)**: `HistogramChart`, `DensityChart`, `CDFChart`, `QQPlotChart`, `ConvergenceChart`, `TornadoChart`, `BoxPlotChart`, `ScatterPlotChart`, `LineChart`, `AreaChart`, `ExportButton`, `chartUtils`.
- **Experiment Management (`components/experiments/`)**: `ExperimentCard`, `ExperimentList`, `ExperimentForm`, `ExperimentComparison`, `TagManager`, `ImportDialog`, `ExportDialog`, `distributions`.
- **Layout (`components/layout/`)**: `AppShell`, `TopNav`, `Sidebar`, `PanelLayout`, `ResizablePanel`, `ErrorBoundary`.
- **Utilities (`utils/cn.ts`)**: Tailwind class-name merging utility.

---

## 4. `@quanteon/app` (`packages/app/src/`)

Interactive browser-based quantitative research workbench built on Vite + React:

| Page (`src/pages/`) | Purpose |
| --- | --- |
| `Overview.tsx` | Workspace dashboard and quick-launch metrics |
| `SimulationStudio.tsx` | Interactive Monte Carlo & QMC simulation builder with live convergence charts |
| `DistributionExplorer.tsx` | Interactive PDF/CDF/quantile explorer for continuous and discrete distributions |
| `ProbabilityLab.tsx` | Expression-based stochastic model laboratory |
| `RiskAnalysis.tsx` | VaR, CVaR, GPD tail risk, and multi-scenario stress testing |
| `SensitivityAnalysis.tsx` | OAT Tornado diagrams, correlation heatmaps, and Sobol global sensitivity indices |
| `ExperimentHistory.tsx` | Saved experiment versioning and side-by-side distribution comparison |
| `Documentation.tsx` & `Settings.tsx` | Embedded documentation viewer and runtime/GPU preferences |
