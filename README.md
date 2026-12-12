# Quanteon

[![Build Status](https://github.com/xylium117/quanteon/workflows/CI/badge.svg)](https://github.com/xylium117/quanteon/actions/workflows/ci.yml)
[![Version](https://img.shields.io/crates/v/quantcore.svg)](https://crates.io/crates/quantcore)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Documentation](https://docs.rs/quantcore/badge.svg)](https://docs.rs/quantcore)
[![Coverage](https://img.shields.io/codecov/c/github/xylium117/quanteon)](https://codecov.io/gh/xylium117/quanteon)
[![Rust Version](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![TypeScript](https://img.shields.io/badge/typescript-5.6-blue.svg)](https://www.typescriptlang.org)
[![Node Version](https://img.shields.io/badge/node-22%2B-green.svg)](https://nodejs.org)

> **Quanteon** — A dual-runtime quantitative finance ecosystem: a production-grade Rust workspace (7 crates) + a TypeScript monorepo (6 packages) for browser, Node.js, WebAssembly, and GPU-accelerated workloads. Unified mathematical foundations, shared type definitions, and cross-language interoperability.

---

## Overview

Quanteon provides a complete quantitative finance platform implemented in two complementary runtimes:

| Runtime | Packages/Crates | Use Case |
|---------|-----------------|----------|
| **Rust** | 7 crates (`quantcore`, `qdata`, `qallocation`, `qalibrate`, `qexec`, `qvizz`, `qnt`) | High-performance production systems, CLI, backtesting engines, model calibration |
| **TypeScript** | 6 packages (`@quanteon/core`, `@quanteon/backtest`, `@quanteon/data`, `@quanteon/gpu`, `@quanteon/wasm`, `@quanteon/app`) | Browser apps, Node.js services, WebGPU compute, WASM modules, interactive Studio |

**Shared foundations:** Probability axioms, Xoshiro128** RNG, 18 distributions, Sobol/LHS QMC, exact SDE simulation (Broadie–Kaya), reverse-mode AAD, Artzner CVaR, EVT/GPD tail risk, robust portfolio optimization (KKT/DRO/HRP/Deep/MPC), rBergomi rough volatility, path signatures, FNO/Neural SDEs, QUBO annealing, causal DAGs, L2 event-driven backtesting.

---

## Crates (Rust Workspace)

| Crate | Version | Description | Status | Key Features |
|-------|---------|-------------|--------|--------------|
| **[quantcore](quantcore)** | `0.2` | Foundational math: 7 RNGs (PCG64, ChaCha, Philox, Xoshiro128**), 18 distributions, descriptive/inferential statistics, Monte Carlo (5 VR methods + QMC: Sobol, Halton, Niederreiter), analytical pricing (6 option types) | ✅ Stable | `stats`, `serde`, `rayon` |
| **[qdata](qdata)** | `0.1` | Market data: 7 providers (Yahoo, Binance, Coinbase free; Alpha Vantage, Polygon, Twelve Data, IEX keyed), 3 storage backends (Memory, Parquet, DuckDB), validation (OHLC, gaps, outliers, splits, dividends), fixed-precision `Price`/`Volume` (i64, 8dp) | ✅ Stable | `provider-*`, `storage-*`, `mock` |
| **[qallocation](qallocation)** | `0.1` | Portfolio optimization: 8 objectives (Mean-Variance, CVaR, Max Diversification, Entropy, Max Sharpe, Min Variance, Max Return, Risk Parity), 6 risk models (SampleCov, Ledoit-Wolf, OAS, ConstantCorr, Factor, Robust), 5 returns estimators (SampleMean, CAPM, Factor, Black-Litterman, Shrinkage), 4 solvers (OSQP, ADMM, InteriorPoint, GradientDescent), fluent `PortfolioBuilder` | ✅ Stable | `osqp`, `serde` |
| **[qalibrate](qalibrate)** | `0.1` | Model calibration: MLE (BFGS/L-BFGS/Nelder-Mead, profile likelihood, Fisher/sandwich covariance), Bayesian (multi-chain NUTS with dual averaging, HMC, ADVI), 21 financial models (GARCH/EGARCH/GJR/FIGARCH/HAR-RV; Heston/Bates/SABR/3-2/Rough; Merton/Kou; Nelson-Siegel/Svensson/SmithWilson/HJM; Gaussian/Student-t/Clayton/Gumbel/Frank/Vine copulas), diagnostics (R-hat, ESS, AIC/BIC/WAIC/LOO, PPC) | 🚧 Beta | `serde`, `rayon` |
| **[qexec](qexec)** | `0.1` | Event-driven backtesting: discrete event simulation (real-time, fast-forward, step), 7 execution models (Market, Limit, Stop, TWAP, VWAP, Implementation Shortfall/Almgren-Chriss, Adaptive), transaction costs (commissions, slippage, spread, market impact), portfolio management (margin, leverage), analytics (returns, drawdowns, Sharpe/Sortino/Calmar, Fama-French 5-factor attribution, trade analysis), parallel backtesting, CPCV | 🚧 Beta | `osqp`, `serde` |
| **[qvizz](qvizz)** | `0.1` | Visualization: 33 chart types across 8 categories (Distributions, Scatter, Time Series, Categorical, Statistical, Correlation, 3D, Financial), 4 render backends (SVG, Plotly JSON/HTML, Canvas 2D, WebGL2), 4 frontends (Rust, CLI, Python via PyO3, WASM via wasm-bindgen), theme system (Light/Dark/Auto, 8 palettes incl. ColorblindSafe/Viridis/Plasma/Cividis/Category10/Tableau10), Quanteon adapters for all crates | 🚧 Alpha | `svg`, `plotly`, `canvas`, `webgl`, `python`, `wasm`, `cli` |
| **[qnt](qnt)** | `0.1` | Unified CLI: all crate commands + experiment management (init/run/diff/export/reproduce with Blake3 artifact store), batch pipelines (submit/sweep/DAG/schedule), reporting (HTML/PDF/Markdown/Jupyter), TUI dashboard (ratatui), config profiles (figment TOML), plugins (libloading/semver), shell completions | 🚧 Alpha | `core-integration`, `tui`, `plugins` |

---

## Packages (TypeScript Monorepo `@quanteon/*`)

| Package | Description | Status | Key Features |
|---------|-------------|--------|--------------|
| **[@quanteon/core](packages/core)** | Shared math: RNG (Xoshiro128**), 18 distributions, moments, Monte Carlo/QMC, exact SDEs (GBM, CIR, Broadie–Kaya), reverse-mode AAD for Greeks, risk/sensitivity (CVaR, EVT/GPD, Sobol indices) | ✅ Stable | Tree-shakeable, JSDoc, benchmarks |
| **[@quanteon/backtest](packages/backtest)** | L2 order book reconstruction (min-heap), event-driven engine, 6 execution models (Almgren-Chriss TWAP/VWAP/IS), CPCV purged/embargoed K-fold, performance attribution (Fama-French 5-factor) | ✅ Stable | WASM-ready, streaming |
| **[@quanteon/data](packages/data)** | 7 data providers, Brownlees–Gallo cleaning, feature store (TA-Lib compatible), timeframe resampling, Parquet/DuckDB storage adapters | ✅ Stable | Offline-first, streaming |
| **[@quanteon/gpu](packages/gpu)** | WebGPU compute: WGSL kernels for Monte Carlo, SDEs, matrix ops, option pricing; SIMD fallbacks; shader auto-tuning | 🚧 Beta | WebGPU, WASM fallback |
| **[@quanteon/wasm](packages/wasm)** | wasm-bindgen bindings: all `@quanteon/core` + `@quanteon/backtest` APIs exposed to JS/TS; SIMD + threads via `wasm32-wasip1-threads` | 🚧 Beta | Near-native speed |
| **[@quanteon/app](packages/app)** | Studio: 14-page React/TypeScript app (Dashboard, Portfolio Lab, Backtest Designer, Calibration Studio, Data Explorer, Research Notebook, Model Zoo, GPU Monitor, Experiment Tracker, Report Builder, Settings, Docs, About, Changelog) | 🚧 Alpha | Vite, Tailwind, shadcn/ui |

---

## Architecture

### Crate Dependency Graph (Rust)

```mermaid
graph LR
    subgraph "Foundation"
        QC[quantcore<br/>RNG · Distributions<br/>Stats · Monte Carlo · Pricing]
    end

    subgraph "Domain"
        QD[qdata<br/>Providers · Storage<br/>Validation · Types]
        QA[qallocation<br/>Optimization · Risk<br/>Returns · Constraints]
    end

    subgraph "Application"
        QAL[qalibrate<br/>MLE · Bayesian MCMC<br/>Models · Diagnostics]
        QE[qexec<br/>Engine · Execution<br/>Costs · Analytics]
        QV[qvizz<br/>Charts · Backends<br/>Adapters · Frontends]
        QN[qnt<br/>CLI · Experiments<br/>Batch · Reports · TUI]
    end

    %% Foundation → Domain
    QD --> QC
    QA --> QC
    QA --> QD

    %% Domain → Application
    QAL --> QC
    QAL --> QD
    QAL --> QA

    QE --> QC
    QE --> QD
    QE --> QA

    QV --> QC
    QV --> QD
    QV --> QA
    QV --> QAL
    QV --> QE

    QN --> QC
    QN --> QD
    QN --> QA
    QN --> QAL
    QN --> QE
    QN --> QV

    classDef foundation fill:#1e3a5f,color:#fff,stroke:#3a7bd5
    classDef domain fill:#2d5a3d,color:#fff,stroke:#4caf50
    classDef app fill:#5a3d2d,color:#fff,stroke:#ff9800

    class QC foundation
    class QD,QA domain
    class QAL,QE,QV,QN app
```

### Package Dependency Graph (TypeScript)

```mermaid
graph LR
    CORE[@quanteon/core]
    BT[@quanteon/backtest]
    DATA[@quanteon/data]
    GPU[@quanteon/gpu]
    WASM[@quanteon/wasm]
    APP[@quanteon/app]

    BT --> CORE
    DATA --> CORE
    GPU --> CORE
    WASM --> CORE
    WASM --> BT
    APP --> CORE
    APP --> BT
    APP --> DATA
    APP --> GPU
    APP --> WASM
```

---

## Documentation

### Mathematical Textbook & Specification (TypeScript)

**12-chapter monograph** with KaTeX derivations, Mermaid diagrams, and executable code examples:

| Chapter | Title | Topics |
|---------|-------|--------|
| **Ch. 0** | Audit & Truth Matrix | Implementation status vs. planned, coverage matrix |
| **Ch. 1** | System Architecture | Overview, standards, cross-runtime type mapping |
| **Ch. 2** | Probability, PRNG & Moments | Xoshiro128**, 18 distributions, moments, characteristic functions |
| **Ch. 3** | Monte Carlo & QMC | Sobol, LHS, antithetic, control variates, importance sampling, CE-IS |
| **Ch. 4** | Exact SDEs & Reverse AAD | GBM, CIR, Broadie–Kaya, adjoint algorithmic differentiation for Greeks |
| **Ch. 5** | Tail Risk & Sensitivity | Artzner CVaR, EVT/GPD, common random numbers, Sobol sensitivity indices |
| **Ch. 6** | Portfolio Optimization | KKT, robust DRO, HRP, Deep RL, MPC, Black-Litterman, cardinality |
| **Ch. 7** | rBergomi, Signatures, FNO, SQA, Causal | Rough volatility, path signatures, Fourier neural operators, QUBO, causal DAGs |
| **Ch. 8** | Event-Driven Backtesting | Min-heap L2 book, Almgren–Chriss, CPCV, factor attribution |
| **Ch. 9** | Market Data Fabric | 7 providers, Brownlees–Gallo, feature store, Parquet/DuckDB |
| **Ch. 10** | Systems, GPU, WASM & Studio | AST/JIT, SIMD, SAB, WebGPU/WGSL, WASM threads, 14-page Studio |
| **Ch. 11** | Bibliography | APA 7th edition: textbooks, papers, algorithms, standards |

**Live:** [`docs/ts/index.html`](docs/ts/index.html) — interactive with chapter TOC, pager, search, theme toggle.

### Rust API Reference (rustdoc)

Generated for all 7 crates: [`docs/quantcore`](docs/quantcore), [`docs/qdata`](docs/qdata), [`docs/qallocation`](docs/qallocation), [`docs/qexec`](docs/qexec), [`docs/qalibrate`](docs/qalibrate), [`docs/qvizz`](docs/qvizz).

### Additional Resources

| Resource | Link |
|----------|------|
| Architecture Deep-Dive | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Development Plan | [DEVELOPMENT_PLAN.md](DEVELOPMENT_PLAN.md) |
| Examples | [examples/](examples/) |
| Changelog | [CHANGELOG.md](CHANGELOG.md) |
| Cargo Workspace | [Cargo.toml](Cargo.toml) |
| npm Workspace | [package.json](package.json) |

---

## Quick Start

### Rust Crates

```toml
# Cargo.toml
[dependencies]
quantcore = { version = "0.2", features = ["stats", "serde", "rayon"] }
qdata     = { version = "0.1", features = ["provider-yahoo", "storage-parquet"] }
qallocation = { version = "0.1", features = ["osqp", "serde"] }
qalibrate = { version = "0.1", features = ["serde", "rayon"] }
qexec     = { version = "0.1", features = ["osqp", "serde"] }
qvizz     = { version = "0.1", features = ["svg", "plotly"] }
qnt       = { version = "0.1", features = ["core-integration"] }
```

**MSRV:** Rust 1.89+ (Edition 2024)

### CLI (qnt)

```bash
# Pre-built binary
cargo binstall qnt

# From source
cargo install --git https://github.com/xylium117/quanteon --locked qnt
```

### TypeScript Packages

```bash
# npm
npm install @quanteon/core @quanteon/backtest @quanteon/data @quanteon/gpu @quanteon/wasm @quanteon/app

# pnpm (recommended for monorepo)
pnpm add @quanteon/core @quanteon/backtest @quanteon/data @quanteon/gpu @quanteon/wasm @quanteon/app
```

```typescript
// @quanteon/core
import { Xoshiro128StarStar, Normal, MonteCarlo, broadieKaya } from '@quanteon/core';

const rng = new Xoshiro128StarStar(42n);
const normal = new Normal(0, 1);
const samples = normal.sample(rng, 1_000_000);

// @quanteon/backtest
import { BacktestEngine, AlmgrenChriss, L2OrderBook } from '@quanteon/backtest';

// @quanteon/wasm (browser/Node)
import init, { wasmMonteCarlo } from '@quanteon/wasm';
await init();
const result = wasmMonteCarlo(100_000);
```

---

## Configuration

Quanteon uses layered TOML via [figment](https://github.com/SergioBenitez/Figment) (Rust) and TypeScript config objects (TS):

```toml
# ~/.config/qnt/config.toml
[profile.default]
data.provider = "yahoo"
data.storage = "parquet"
data.path = "~/.quanteon/data"
output.format = "table"

[profile.research]
data.provider = "mock"
backtest.execution = "market"
backtest.costs.commission = 0.0

[profile.production]
data.provider = "polygon"
data.storage = "duckdb"
backtest.execution = "twap"
backtest.costs.commission = 0.003
batch.backend = "kubernetes"

[experiment]
store = "~/.quanteon/experiments"
remote = "s3://my-bucket/quanteon"

[batch]
backend = "local"
parallelism = 8
queue = "redis://localhost:6379"
```

```bash
# Environment overrides
QUANTEON_CONFIG=/path/to/config.toml
QUANTEON_PROFILE=production
QUANTEON_WORKDIR=/workspace
NO_COLOR=1
QUANTEON_LOG=debug
```

---

## Development

### Prerequisites

- **Rust** 1.89+ (`rustup default stable`)
- **Node.js** 22+ / **pnpm** 9+
- `cargo-nextest` for testing: `cargo install cargo-nextest`

### Build & Test (Rust)

```bash
# Build all crates
cargo build --workspace --release

# Run tests
cargo nextest run --workspace

# Run with specific features
cargo nextest run -p qallocation --features "osqp serde"
cargo nextest run -p qalibrate --features "serde rayon"

# Lint
cargo clippy --workspace --all-features -- -D warnings

# Format
cargo fmt --check

# Security audit
cargo audit
```

### Build & Test (TypeScript)

```bash
# Install deps
pnpm install

# Build all packages
pnpm build

# Type-check
pnpm typecheck

# Test
pnpm test

# Lint
pnpm lint

# Format
pnpm format
```

### Benchmarks

```bash
# Rust benchmarks
cd quantcore/benches && ./run.ps1 -Quick
cd qallocation/benches && ./run.ps1 -Quick
cd qexec/benches && ./run.ps1 -Quick

# TypeScript benchmarks (Vitest bench)
pnpm bench
```

---

## Contributing

We welcome contributions! See [CONTRIBUTING.md](.github/CONTRIBUTING.md) for:

- Development setup
- Coding standards (Rust 2024, TypeScript strict, `cargo fmt`, `pnpm format`)
- Testing requirements (unit, integration, property-based)
- Pull request process
- Release process

### Code Style

- **Rust:** `cargo fmt`, `cargo clippy -D warnings`, `#![warn(missing_docs)]` on public API
- **TypeScript:** `pnpm format`, `pnpm lint`, strict mode, JSDoc on exported symbols
- No warnings allowed in CI

---

## License

Dual-licensed under **MIT OR Apache-2.0**.

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

See [LICENSE](LICENSE) for details.

---

## Security

Report vulnerabilities privately via [Security Policy](.github/SECURITY.md).

---

## Community

- **GitHub Discussions:** [github.com/xylium117/quanteon/discussions](https://github.com/xylium117/quanteon/discussions)
- **Discord:** [discord.gg/quanteon](https://discord.gg/quanteon)
- **Twitter:** [@quanteon_rs](https://twitter.com/quanteon_rs)
- **Email:** hello@quanteon.org

---

## Citation

```bibtex
@software{quanteon,
  title = {Quanteon: A Dual-Runtime Quantitative Finance Ecosystem},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.2.0},
  note = {Rust workspace (7 crates) + TypeScript monorepo (6 packages)}
}
```

Individual crates/packages can be cited separately — see each crate's README for specific citations.

---

## Acknowledgments

Quanteon builds upon the excellent work of the Rust and TypeScript scientific computing ecosystems:

**Rust:** `nalgebra`, `rand`/`rand_distr`, `statrs`, `osqp`, `argmin`, `serde`, `tokio`, `axum`/`tonic`, `plotly`/`svg`/`wasm-bindgen`, `clap`, `figment`, `ratatui`, `polars`, `arrow`, `parquet`, `duckdb`

**TypeScript:** `d3`, `katex`, `mermaid`, `marked`, `highlight.js`, `vite`, `tailwindcss`, `shadcn/ui`, `react`, `zustand`, `wouter`, `dexie`, `sql.js`, `onnxjs`, `webgpu-utils`

And the broader quantitative finance research community whose publications inspire our implementations.

---

_Built with ❤️ by the Quanteon team and contributors._