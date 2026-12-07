# Quanteon

[![Build Status](https://github.com/xylium117/quanteon/workflows/CI/badge.svg)](https://github.com/xylium117/quanteon/actions/workflows/ci.yml)
[![Version](https://img.shields.io/crates/v/quantcore.svg)](https://crates.io/crates/quantcore)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Documentation](https://docs.rs/quantcore/badge.svg)](https://docs.rs/quantcore)
[![Coverage](https://img.shields.io/codecov/c/github/xylium117/quanteon)](https://codecov.io/gh/xylium117/quanteon)
[![Rust Version](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Discord](https://img.shields.io/discord/1234567890?label=Discord&logo=discord&color=5865F2)](https://discord.gg/quanteon)

> **Quanteon** — A production-grade, modular quantitative finance ecosystem in Rust. Seven integrated crates covering core mathematics, market data, portfolio optimization, model calibration, backtesting, visualization, and a unified CLI.

---

## Overview

Quanteon is a comprehensive quantitative finance platform built in Rust for performance, safety, and concurrency. It provides a complete suite of tools for quantitative research and production systems — from foundational mathematics to end-to-end workflow automation.

### Design Philosophy

| Principle             | Description                                                                                                                  |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| **Modular**           | Each crate is independently usable with minimal dependencies                                                                 |
| **Composable**        | Crates integrate seamlessly through well-defined traits and adapters                                                         |
| **Production-Ready**  | Comprehensive error handling, observability, validation, and testing                                                         |
| **Performance-First** | Zero-cost abstractions, SIMD-friendly, parallel by default                                                                   |
| **Type-Safe**         | Leverages Rust's type system for domain correctness (fixed-precision prices, validated parameters, constrained optimization) |

---

## Crates

| Crate                          | Version | Description                                                                                                                                                                                                                                                                                                                                                                                                                                        | Status    | Features                                                    |
| ------------------------------ | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- | ----------------------------------------------------------- |
| **[quantcore](quantcore)**     | `0.2`   | Foundational math: 7 RNGs (PCG64, ChaCha, Philox...), 9 distributions, statistics (descriptive, correlation, hypothesis tests), Monte Carlo with 5 variance reduction methods + QMC (Sobol, Halton, Niederreiter), analytical pricing for 6 option types                                                                                                                                                                                           | ✅ Stable | `stats`, `serde`, `rayon`                                   |
| **[qdata](qdata)**             | `0.1`   | Market data ingestion: 6 providers (Yahoo, Binance, Coinbase free; Alpha Vantage, Polygon, Twelve Data keyed), 3 storage backends (Memory, Parquet, DuckDB), validation (OHLC, gaps, outliers, duplicates), fixed-precision `Price`/`Volume` (i64, 8dp)                                                                                                                                                                                            | ✅ Stable | `provider-*`, `storage-*`, `mock`                           |
| **[qallocation](qallocation)** | `0.1`   | Portfolio optimization: 8 objectives (Mean-Variance, CVaR, Max Diversification, Entropy, Max Sharpe, Min Variance, Max Return, Risk Parity), 6 risk models (SampleCov, Ledoit-Wolf, OAS, ConstantCorr, Factor, Robust), 5 returns estimators (SampleMean, CAPM, Factor, Black-Litterman, Shrinkage), 4 solvers (OSQP, ADMM, InteriorPoint, GradientDescent), fluent `PortfolioBuilder`                                                             | ✅ Stable | `osqp`, `serde`                                             |
| **[qalibrate](qalibrate)**     | `0.1`   | Model calibration & inference: MLE (BFGS/L-BFGS/Nelder-Mead, profile likelihood, Fisher/sandwich covariance), Bayesian (multi-chain NUTS with dual averaging, HMC, ADVI), 21 financial models (GARCH/EGARCH/GJR/FIGARCH/HAR-RV; Heston/Bates/SABR/3-2/Rough; Merton/Kou; Nelson-Siegel/Svensson/SmithWilson/HJM; Gaussian/Student-t/Clayton/Gumbel/Frank/Vine copulas), diagnostics (R-hat, ESS, AIC/BIC/WAIC/LOO, residual tests, PPC)            | 🚧 Beta   | `serde`, `rayon`                                            |
| **[qexec](qexec)**             | `0.1`   | Event-driven backtesting: discrete event simulation (real-time, fast-forward, step), 7 execution models (Market, Limit, Stop, TWAP, VWAP, Implementation Shortfall/Almgren-Chriss, Adaptive), transaction costs (commissions, slippage, spread, market impact), portfolio management (margin, leverage), analytics (returns, drawdowns, Sharpe/Sortino/Calmar, Fama-French 5-factor attribution, trade analysis), parallel backtesting             | 🚧 Beta   | `osqp`, `serde`                                             |
| **[qvizz](qvizz)**             | `0.1`   | Visualization ecosystem: 33 chart types across 8 categories (Distributions, Scatter, Time Series, Categorical, Statistical, Correlation, 3D, Financial, Specialized), 4 render backends (SVG, Plotly JSON/HTML, Canvas 2D, WebGL2), 4 frontends (Rust, CLI, Python via PyO3, WASM via wasm-bindgen), theme system (Light/Dark/Auto, 8 palettes incl. ColorblindSafe/Viridis/Plasma/Cividis/Category10/Tableau10), Quanteon adapters for all crates | 🚧 Alpha  | `svg`, `plotly`, `canvas`, `webgl`, `python`, `wasm`, `cli` |
| **[qnt](qnt)**                 | `0.1`   | Unified CLI: all crate commands + experiment management (init/run/diff/export/reproduce with Blake3 artifact store), batch pipelines (submit/sweep/DAG/schedule), reporting (HTML/PDF/Markdown/Jupyter), TUI dashboard (ratatui), config profiles (figment TOML), plugins (libloading/semver), shell completions                                                                                                                                   | 🚧 Alpha  | `core-integration`, `tui`, `plugins`                        |

---

## Architecture

### Crate Dependency Graph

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

### Workspace Structure (Treemap View)

```mermaid
graph TD
    QUANTEON[quanteon<br/>workspace root]

    QUANTEON --> QC[quantcore]
    QUANTEON --> QD[qdata]
    QUANTEON --> QA[qallocation]
    QUANTEON --> QAL[qalibrate]
    QUANTEON --> QE[qexec]
    QUANTEON --> QV[qvizz]
    QUANTEON --> QN[qnt]
    QUANTEON --> QAPI[quanteon-api]
    QUANTEON --> EX[examples/]
    QUANTEON --> SC[scripts/]
    QUANTEON --> K8S[k8s/]
    QUANTEON --> GR[graphql/]
    QUANTEON --> PR[proto/]
    QUANTEON --> SR[src/]

    QC --> QCB[benches/]
    QC --> QCS[src/]
    QC --> QCT[tests/]

    QD --> QDS[src/]
    QD --> QDT[tests/]

    QA --> QAS[src/]
    QA --> QAB[benches/]
    QA --> QAT[tests/]

    QAL --> QALB[benches/]
    QAL --> QALS[src/]
    QAL --> QALT[tests/]

    QE --> QEB[benches/]
    QE --> QES[src/]
    QE --> QET[tests/]

    QV --> QVC[qvizz-core]
    QV --> QVA[qvizz-adapters]
    QV --> QVCH[qvizz-charts]
    QV --> QVB[qvizz-backends]
    QV --> QVCL[qvizz-cli]
    QV --> QVPY[qvizz-python]
    QV --> QVW[qvizz-wasm]
    QV --> QVD[docs/]
    QV --> QVEX[examples/]

    QN --> QNS[src/]
    QN --> QNB[benches/]

    classDef ws fill:#0d1117,color:#fff,stroke:#30363d
    classDef crate fill:#161b22,color:#fff,stroke:#30363d
    classDef sub fill:#21262d,color:#8b949e,stroke:#30363d

    class QUANTEON ws
    class QC,QD,QA,QAL,QE,QV,QN,QAPI crate
    class QCB,QCS,QCT,QDS,QDT,QAS,QAB,QAT,QALB,QALS,QALT,QEB,QES,QET,QVC,QVA,QVCH,QVB,QVCL,QVPY,QVW,QVD,QVEX,QNS,QNB,EX,SC,K8S,GR,PR,SR sub
```

---

## Quick Start

### Installation

#### Rust Crates

Add to your `Cargo.toml`:

```toml
[dependencies]
# Core mathematics
quantcore = { version = "0.2", features = ["stats", "serde", "rayon"] }

# Market data
qdata = { version = "0.1", features = ["provider-yahoo", "storage-memory"] }

# Portfolio optimization
qallocation = { version = "0.1", features = ["osqp", "serde"] }

# Model calibration
qalibrate = { version = "0.1", features = ["serde", "rayon"] }

# Backtesting
qexec = { version = "0.1", features = ["osqp", "serde"] }

# Visualization
qvizz = { version = "0.1", features = ["svg", "plotly"] }

# Full ecosystem (all integrations)
qnt = { version = "0.1", features = ["core-integration"] }
```

**MSRV:** Rust 1.89+ (Edition 2024)

#### CLI (qnt)

```bash
# Pre-built (recommended)
cargo binstall qnt

# Or from source
cargo install --git https://github.com/xylium117/quanteon --locked qnt
```

---

## Examples

### 1. Core Mathematics (quantcore)

```rust
use quantcore::{rng::Pcg64, distributions::Normal, stats::descriptive, compute::MonteCarloEngine};
use quantcore::rng::SeedableRng;

// RNG with jump-ahead for parallel streams
let mut rng = Pcg64::seed_from_u64(42);
let mut rng_worker = rng.clone();
rng_worker.jump(); // Advance by 2^64 steps

// Distributions
let normal = Normal::new(0.0, 1.0)?;
let samples: Vec<f64> = normal.sample_n(&mut rng, 1_000_000);
let pdf = normal.pdf(0.0);       // ~0.399
let cdf = normal.cdf(1.96);      // ~0.975

// Statistics (requires `stats` feature)
let mean = descriptive::mean(&samples);
let (q1, median, q3) = descriptive::quartiles(&samples).unwrap();

// Monte Carlo with variance reduction
let config = MonteCarloConfig::new()
    .with_paths(100_000)
    .with_variance_reduction(VarianceReductionMethod::Antithetic)
    .with_seed(42);

let engine = MonteCarloEngine::new(config);
let result = engine.run(|rng, path| {
    // GBM path simulation for option pricing
    Ok(payoff)
})?;

println!("Price: {:.4} ± {:.4}", result.mean, result.std_error);
```

### 2. Market Data (qdata)

```rust
use qdata::{DataConfigBuilder, ProviderConfigBuilder, types::Timeframe};
use qdata::providers::ProviderFactory;
use qdata::storage::{StorageFactory, StorageBackend, StorageConfig, PartitionStrategy};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Free provider (no API key)
    let config = DataConfigBuilder::new()
        .with_provider("yahoo", ProviderConfigBuilder::new("yahoo").enabled(true))
        .build();

    let provider = ProviderFactory::create("yahoo", config.get_provider("yahoo").unwrap())?;

    // Fetch daily bars
    let bars = provider.get_bars(
        "AAPL",
        Timeframe::Day1,
        &qdata::types::TimeRange::last_days(252),
        None,
    ).await?;

    // Validate data quality
    use qdata::validation::{DataValidator, ValidationConfig, OutlierMethod};
    let validator = DataValidator::with_config(ValidationConfig {
        check_ohlc: true, check_gaps: true, check_outliers: true,
        outlier_method: OutlierMethod::IQR, min_quality_score: 0.95,
        ..Default::default()
    });
    let quality = validator.validate_bars(&bars, "AAPL", Timeframe::Day1)?;
    println!("Quality: {:.1}%", quality.quality_score * 100.0);

    // Store to Parquet (columnar, partitioned, compressed)
    let storage = StorageFactory::create(&StorageConfig {
        backend: StorageBackend::Parquet,
        path: Some("/data/market".into()),
        partition_by: PartitionStrategy::SymbolTimeframeDate,
        compression: Some("zstd".into()),
        ..Default::default()
    })?;
    storage.write_bars(&bars).await?;

    Ok(())
}
```

### 3. Portfolio Optimization (qallocation)

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType, ReturnsEstimatorType};

// One-liner with defaults
let weights = PortfolioBuilder::quick(vec!["AAPL", "GOOGL", "MSFT", "AMZN"])?;

// Full configuration
let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MaxSharpe)
    .risk_model(RiskModelType::LedoitWolf)
    .returns_estimator(ReturnsEstimatorType::BlackLitterman {
        config: BlackLittermanConfig {
            views: vec![BLView {
                portfolio: DVector::from_vec(vec![1.0, -1.0, 0.0, 0.0]),
                expected_return: 0.05,
                confidence: 10.0,
            }],
            ..Default::default()
        }
    })
    .constraints(|c| c
        .long_only()
        .max_weight(0.3)
        .min_weight(0.02)
        .max_turnover(0.15, &current_weights)
        .sector("Tech", vec!["AAPL", "MSFT"], 0.5)
        .factor_exposure("Market", 1.0, 0.1)
        .cardinality(20)
    )
    .returns_data(returns)  // From qdata
    .solver(SolverType::OSQP)
    .quick()?;

// Efficient frontier
let frontier = EfficientFrontier::new()
    .objective(ObjectiveType::MeanVariance { risk_aversion: 1.0 })
    .risk_model(RiskModelType::FactorModel { n_factors: 5 })
    .returns_data(returns)
    .n_portfolios(50)
    .build()?;

for (risk, ret, weights) in frontier.points() {
    println!("Risk: {:.4}, Return: {:.4}", risk, ret);
}
```

### 4. Model Calibration (qalibrate)

```rust
use qalibrate::{CalibrationData, CalibrationProblem, MLEEstimator, NUTSEstimator, Prior};
use qalibrate::models::{Garch11, HestonModel};
use quantcore::distributions::{Normal, Gamma};

// MLE: GARCH(1,1)
let model = Arc::new(Garch11);
let data = CalibrationData::univariate(returns);
let problem = CalibrationProblem::new(model, data)?;
let result = MLEEstimator::new()
    .method(OptimMethod::LBFGS)
    .multi_start(10)
    .profile_likelihood(true)
    .estimate(&problem)?;

println!("ω={:.6}, α={:.6}, β={:.6}", result.parameters[0], result.parameters[1], result.parameters[2]);
println!("LogLik: {:.4}, AIC: {:.4}", result.log_likelihood, result.aic);

// Bayesian: Heston Model
let priors = vec![
    Prior::Normal(Normal::new(0.04, 0.02).unwrap()),   // θ (long-run variance)
    Prior::Normal(Normal::new(2.0, 1.0).unwrap()),      // κ (mean reversion)
    Prior::Gamma(Gamma::new(2.0, 1.0).unwrap()),        // σᵥ (vol of vol)
    Prior::Normal(Normal::new(-0.5, 0.3).unwrap()),     // ρ (correlation)
    Prior::Normal(Normal::new(0.04, 0.02).unwrap()),    // v₀ (initial variance)
];

let model = Arc::new(HestonModel);
let data = CalibrationData::options(options_data);
let problem = CalibrationProblem::new(model, data)?.with_priors(priors);

let result = NUTSEstimator::new()
    .chains(4)
    .draws(2000)
    .warmup(1000)
    .target_accept(0.8)
    .estimate(&problem)?;

println!("Posterior mean: {:?}", result.posterior_mean());
println!("R-hat: {:?}", result.rhat());

// Posterior predictive checks
let ppc = PosteriorPredictive::new(&result).n_simulations(1000).run()?;
println!("PPC p-value: {:.4}", ppc.p_value());
```

### 5. Backtesting (qexec)

```rust
use qexec::{Engine, EngineConfig, Strategy, execution::*, costs::*};

// Define strategy
struct MeanReversion {
    window: usize,
    threshold: f64,
}

impl Strategy for MeanReversion {
    fn on_bar(&mut self, bar: &Bar, portfolio: &Portfolio, clock: &Clock) -> Vec<Order> {
        let zscore = portfolio.indicators().zscore("close", self.window);
        if zscore < -self.threshold && !portfolio.is_long("SPY") {
            vec![Order::market_buy("SPY", 1000)]
        } else if zscore > self.threshold && portfolio.is_long("SPY") {
            vec![Order::market_sell("SPY", 1000)]
        } else {
            vec![]
        }
    }
}

// Configure engine with execution models & costs
let config = EngineConfig::builder()
    .initial_capital(1_000_000.0)
    .commission(CommissionModel::per_share(0.005))
    .slippage(SlippageModel::sqrt_volume(10.0))
    .market_impact(MarketImpactModel::almgren_chriss(0.1, 0.05, 0.2, 1_000_000.0))
    .execution_model(ExecutionModel::TWAP { duration: Duration::minutes(30), slices: 10 })
    .build();

let data_feed = DataFeed::from_parquet("data/spy_1m.parquet")?;
let mut engine = Engine::new(config, data_feed);
let mut strategy = MeanReversion { window: 20, threshold: 2.0 };
let result = engine.run(&mut strategy)?;

// Analytics
let analytics = PerformanceAnalytics::new(&result)
    .risk_free_rate(0.02)
    .benchmark("SPY");

println!("Return: {:.2}%", analytics.total_return() * 100.0);
println!("Sharpe: {:.2}", analytics.sharpe_ratio());
println!("Max DD: {:.2}%", analytics.max_drawdown() * 100.0);
println!("VaR 95%: {:.2}%", analytics.var(0.95) * 100.0);

// Factor attribution (Fama-French 5)
let attribution = Attribution::new(&result, FactorModel::FamaFrench5);
println!("Alpha: {:.2}%", attribution.alpha() * 100.0);
println!("Beta: {:.2}", attribution.beta());
```

### 6. Visualization (qvizz)

```rust
use qvizz::{Chart, ChartConfig, ChartData, ChartType, BackendKind, Theme, Palette};
use qvizz::adapters::{qallocation::EfficientFrontierAdapter, qexec::EquityCurveAdapter};

// Rust: Efficient frontier (Plotly interactive)
let config = ChartConfig::new(ChartType::Scatter)
    .title("Efficient Frontier")
    .theme(Theme::Dark)
    .palette(Palette::Viridis)
    .width(1000).height(700);

let chart = Chart::new(config)?;
let html = chart.render(&frontier_data, BackendKind::PlotlyHtml)?;
std::fs::write("frontier.html", html)?;

// Via Quanteon adapters
let frontier_chart = EfficientFrontierAdapter::new(&frontier);
frontier_chart.plot().title("Efficient Frontier").render(BackendKind::PlotlyHtml)?;

let equity_chart = EquityCurveAdapter::plot(&backtest_result);
equity_chart.render(BackendKind::Svg)?;
```

### 7. CLI (qnt)

```bash
# Market data
qnt data fetch --provider yahoo --symbols AAPL,MSFT,GOOGL --start 2023-01-01 --end 2024-01-01 --interval 1d --output data.parquet
qnt data validate --input data.parquet --check gaps,outliers,splits,dividends

# Portfolio optimization
qnt portfolio optimize --method mean_variance --risk-model ledot_wolf --target-return 0.15 --output weights.json
qnt portfolio optimize --method black_litterman --views views.yaml --prior market_cap

# Calibration
qnt calibration estimate --model heston --data spx_options.parquet --method mle
qnt calibration bayesian --model heston --data spx_options.parquet --prior prior.yaml --chains 4 --draws 2000
qnt calibration diagnose --chains chains.nc --rhat 1.01 --ess 400

# Backtesting
qnt backtest run --strategy mean_reversion --data data.parquet --execution twap --costs config.yaml
qnt backtest analyze --results results/ --tearsheet --output tearsheet.html

# Experiment management
qnt experiment init --name my_strategy --template backtest
qnt experiment run --name my_strategy --params params.yaml --seed 42
qnt experiment diff exp_001 exp_002 --show params,metrics,artifacts
qnt experiment export exp_001 --format html --output report.html
qnt experiment reproduce exp_001 --lockfile --docker --output reproduce/

# Batch & pipelines
qnt batch sweep --param "window=10..50" --command "qnt backtest run --strategy mr --data data.parquet"
qnt batch pipeline --dag pipeline.yaml --parallelism 4

# TUI Dashboard
qnt dashboard --layout portfolio
```

---

## Configuration

Quanteon uses a layered TOML configuration system via [figment](https://github.com/SergioBenitez/Figment):

```toml
# ~/.config/qnt/config.toml
[profile.default]
data.provider = "yahoo"
data.storage = "parquet"
data.path = "~/.quanteon/data"
output.format = "table"
output.color = true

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

[report]
template_dir = "~/.quanteon/templates"
chart_backend = "plotly"
pdf_engine = "chrome"
```

### Environment Overrides

```bash
QUANTEON_CONFIG=/path/to/config.toml
QUANTEON_PROFILE=production
QUANTEON_WORKDIR=/workspace
NO_COLOR=1
QUANTEON_LOG=debug
```

---

## Documentation

| Resource          | Link                                               |
| ----------------- | -------------------------------------------------- |
| **API Reference** | [docs.rs/quanteon](https://docs.rs/quanteon)       |
| **quantcore**     | [docs.rs/quantcore](https://docs.rs/quantcore)     |
| **qdata**         | [docs.rs/qdata](https://docs.rs/qdata)             |
| **qallocation**   | [docs.rs/qallocation](https://docs.rs/qallocation) |
| **qalibrate**     | [docs.rs/qalibrate](https://docs.rs/qalibrate)     |
| **qexec**         | [docs.rs/qexec](https://docs.rs/qexec)             |
| **qvizz**         | [docs.rs/qvizz](https://docs.rs/qvizz)             |
| **qnt**           | [docs.rs/qnt](https://docs.rs/qnt)                 |
| **Architecture**  | [ARCHITECTURE.md](ARCHITECTURE.md)                 |
| **Examples**      | [examples/](examples/)                             |

---

## Development

### Prerequisites

- Rust 1.89+ (`rustup default stable`)
- `cargo-nextest` for testing: `cargo install cargo-nextest`

### Build & Test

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

### Benchmarks

```bash
# quantcore benchmarks
cd quantcore/benches && ./run.ps1 -Quick

# qallocation benchmarks
cd qallocation/benches && ./run.ps1 -Quick

# qexec benchmarks
cd qexec/benches && ./run.ps1 -Quick
```

---

## Contributing

We welcome contributions! Please see [CONTRIBUTING.md](.github/CONTRIBUTING.md) for details on:

- Development setup
- Coding standards (Rust 2024, `cargo fmt`, `cargo clippy`)
- Testing requirements (unit, integration, property-based)
- Pull request process
- Release process

### Code Style

- Follow Rust standard formatting (`cargo fmt`)
- All public API must be documented (`#![warn(missing_docs)]`)
- No warnings allowed (`#![deny(warnings)]` in CI)
- Run `cargo clippy` before committing

---

## License

Dual-licensed under **MIT OR Apache-2.0**.

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

See [LICENSE](LICENSE) for details.

---

## Security

Please report security vulnerabilities privately via our [Security Policy](.github/SECURITY.md).

---

## Community

- **GitHub Discussions**: [github.com/xylium117/quanteon/discussions](https://github.com/xylium117/quanteon/discussions)
- **Discord**: [discord.gg/quanteon](https://discord.gg/quanteon)
- **Twitter**: [@quanteon_rs](https://twitter.com/quanteon_rs)
- **Email**: hello@quanteon.org

---

## Citation

If you use Quanteon in academic work, please cite:

```bibtex
@software{quanteon,
  title = {Quanteon: A Modular Quantitative Finance Ecosystem in Rust},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```

Individual crates can be cited separately — see each crate's README for specific citations.

---

## Acknowledgments

Quanteon builds upon the excellent work of the Rust scientific computing ecosystem:

- **nalgebra** — Linear algebra
- **rand** / **rand_distr** — Random number generation
- **statrs** — Statistical distributions
- **osqp** — Quadratic programming
- **argmin** — Optimization
- **serde** — Serialization
- **tokio** — Async runtime
- **axum** / **tonic** — Web frameworks
- **plotly** / **svg** / **wasm-bindgen** — Visualization
- **clap** — CLI parsing
- **figment** — Configuration
- **ratatui** — TUI

And the broader quantitative finance research community whose publications inspire our implementations.

---

_Built with ❤️ by the Quanteon team and contributors._
