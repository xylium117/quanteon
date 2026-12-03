# qallocation

[![Crates.io](https://img.shields.io/crates/v/qallocation.svg)](https://crates.io/crates/qallocation)
[![Documentation](https://docs.rs/qallocation/badge.svg)](https://docs.rs/qallocation)
[![License](https://img.shields.io/crates/l/qallocation.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qallocation** — Portfolio optimization engine: 8 objective functions (Mean-Variance, CVaR, Max Diversification, Entropy, Max Sharpe, Min Variance, Max Return, Risk Parity with budgets), comprehensive constraint system (linear, box, cardinality, turnover, sector, factor exposure, transaction costs, group), 6 risk models (SampleCov, LedoitWolf, OAS, ConstantCorrelation, FactorModel PCA, RobustCov MCD), 5 returns estimators (SampleMean, CAPM, FactorModel, BlackLitterman with views, James-Stein Shrinkage), 4 solvers (OSQP, ADMM, InteriorPoint, GradientDescent) with factory pattern, analytics (risk decomposition, efficient frontier, Sharpe/Sortino/Calmar/Omega/Information/Treynor/M²/Kappa), and fluent `PortfolioBuilder` API.

---

## Overview

**qallocation** is the portfolio optimization crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides production-grade implementations of:

- **8 Objective Functions** — Mean-Variance, CVaR, Max Diversification, Entropy, Max Sharpe, Min Variance, Max Return, Risk Parity
- **Comprehensive Constraints** — Linear, box, cardinality, turnover, sector, factor exposure, transaction costs, group constraints with fluent builder
- **6 Risk Models** — Sample Covariance, Ledoit-Wolf Shrinkage, OAS, Constant Correlation, Factor Models (PCA), Robust Covariance (MCD)
- **5 Returns Estimators** — Sample Mean, CAPM, Factor Model, Black-Litterman (with views), Shrinkage (James-Stein)
- **4 Solvers** — OSQP (optional), ADMM, Interior Point, Gradient Descent with factory pattern
- **Analytics** — Risk decomposition, efficient frontier, performance metrics (Sharpe, Sortino, Calmar, Omega), diagnostics
- **Builder API** — Fluent `PortfolioBuilder` with `quick()` helper for one-liner optimization

---

## Features

| Feature | Description              | Default |
| ------- | ------------------------ | :-----: |
| `std`   | Standard library support |   ✅    |
| `osqp`  | OSQP QP solver backend   |         |
| `serde` | Serialization via serde  |         |

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
qallocation = { version = "0.1", features = ["osqp", "serde"] }
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Basic Mean-Variance Optimization

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType, ReturnsEstimatorType};

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MeanVariance { risk_aversion: 1.0 })
    .risk_model(RiskModelType::SampleCov)
    .returns_estimator(ReturnsEstimatorType::SampleMean)
    .add_asset("AAPL")
    .add_asset("GOOGL")
    .add_asset("MSFT")
    .quick()?;

println!("Optimal weights: {:?}", weights);
```

### One-Liner with Default Settings

```rust
use qallocation::PortfolioBuilder;

let weights = PortfolioBuilder::quick(vec!["AAPL", "GOOGL", "MSFT"])?;
```

### Risk Parity with Custom Budgets

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType};

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::RiskParity { budgets: Some(vec![0.5, 0.3, 0.2]) })
    .risk_model(RiskModelType::LedoitWolf)
    .constraints(|c| c.long_only().max_weight(0.4).min_weight(0.05))
    .quick()?;
```

### Black-Litterman with Views

```rust
use qallocation::{
    PortfolioBuilder, ObjectiveType, RiskModelType, ReturnsEstimatorType,
    types::{BLView, BlackLittermanConfig}
};
use nalgebra::DVector;

let views = vec![
    BLView {
        portfolio: DVector::from_vec(vec![1.0, -1.0, 0.0]),
        expected_return: 0.05,
        confidence: 10.0,
    },
];

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MeanVariance { risk_aversion: 2.5 })
    .returns_estimator(ReturnsEstimatorType::BlackLitterman {
        config: BlackLittermanConfig { views, ..Default::default() }
    })
    .quick()?;
```

### CVaR Optimization

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType};

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::CVaR { confidence: 0.95 })
    .risk_model(RiskModelType::RobustCov)
    .constraints(|c| c.long_only().max_weight(0.25))
    .quick()?;
```

### Maximum Diversification

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType};

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MaxDiversification)
    .risk_model(RiskModelType::FactorModel { n_factors: 5 })
    .constraints(|c| c.long_only())
    .quick()?;
```

### With Return Data (from qdata)

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType};
use qdata::storage::ParquetStorage;
use qdata::providers::yahoo::YahooProvider;

// Fetch returns data
let provider = YahooProvider::new();
let data = provider.fetch(vec!["AAPL", "GOOGL", "MSFT"], "2023-01-01", "2024-01-01", "1d").await?;
let returns = data.to_returns()?;

// Optimize with empirical data
let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MaxSharpe)
    .risk_model(RiskModelType::LedoitWolf)
    .returns_estimator(ReturnsEstimatorType::SampleMean)
    .returns_data(returns)
    .quick()?;
```

### Efficient Frontier

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, RiskModelType, analytics::EfficientFrontier};

let frontier = EfficientFrontier::new()
    .objective(ObjectiveType::MeanVariance { risk_aversion: 1.0 })
    .risk_model(RiskModelType::SampleCov)
    .returns_estimator(ReturnsEstimatorType::SampleMean)
    .returns_data(returns)
    .n_portfolios(50)
    .build()?;

for (risk, ret, weights) in frontier.points() {
    println!("Risk: {:.4}, Return: {:.4}, Weights: {:?}", risk, ret, weights);
}
```

---

## Objective Functions

| Objective            | Description                        | Parameters                   |
| -------------------- | ---------------------------------- | ---------------------------- |
| `MeanVariance`       | Classic Markowitz w'Σw - λμ'w      | `risk_aversion: f64`         |
| `CVaR`               | Conditional Value-at-Risk          | `confidence: f64`            |
| `MaxDiversification` | Maximize Diversification Ratio     | —                            |
| `Entropy`            | Maximize entropy (diversification) | —                            |
| `MaxSharpe`          | Maximize Sharpe ratio              | `target_risk: Option<f64>`   |
| `MinVariance`        | Minimum variance portfolio         | `target_return: Option<f64>` |
| `MaxReturn`          | Maximum return subject to risk     | `max_risk: f64`              |
| `RiskParity`         | Equal risk contributions           | `budgets: Option<Vec<f64>>`  |

---

## Risk Models

| Model                 | Type       | Description                     |
| --------------------- | ---------- | ------------------------------- |
| `SampleCov`           | Empirical  | Sample covariance matrix        |
| `LedoitWolf`          | Shrinkage  | Ledoit-Wolf optimal shrinkage   |
| `OAS`                 | Shrinkage  | Oracle Approximating Shrinkage  |
| `ConstantCorrelation` | Structured | Constant correlation assumption |
| `FactorModel`         | Factor     | PCA-based factor model          |
| `RobustCov`           | Robust     | Minimum Covariance Determinant  |

---

## Returns Estimators

| Estimator        | Type      | Description                 |
| ---------------- | --------- | --------------------------- |
| `SampleMean`     | Empirical | Arithmetic mean of returns  |
| `CAPM`           | Factor    | Capital Asset Pricing Model |
| `FactorModel`    | Factor    | PCA factor model returns    |
| `BlackLitterman` | Bayesian  | Black-Litterman with views  |
| `Shrinkage`      | Shrinkage | James-Stein shrinkage       |

---

## Solvers

| Solver            | Feature  | Description                                 |
| ----------------- | -------- | ------------------------------------------- |
| `OSQP`            | `osqp`   | Operator Splitting QP (recommended)         |
| `ADMM`            | built-in | Alternating Direction Method of Multipliers |
| `InteriorPoint`   | built-in | Primal-dual interior point                  |
| `GradientDescent` | built-in | First-order gradient descent                |

---

## Constraints

```rust
use qallocation::PortfolioBuilder;

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MeanVariance { risk_aversion: 1.0 })
    .constraints(|c| {
        c.long_only()                           // w_i >= 0
         .max_weight(0.3)                       // w_i <= 0.3
         .min_weight(0.01)                      // w_i >= 0.01 (if > 0)
         .max_turnover(0.2, &current_weights)   // sum|w_i - w0_i| <= 0.2
         .sector("Tech", vec!["AAPL", "MSFT"], 0.5)  // sector exposure <= 50%
         .sector("Finance", vec!["JPM", "BAC"], 0.3)
         .factor_exposure("Market", 1.0, 0.1)   // beta in [0.9, 1.1]
         .factor_exposure("Size", -0.5, 0.2)    // size tilt
         .cardinality(15)                       // max 15 non-zero positions
         .transaction_costs(&cost_model)        // incorporate T-costs
         .group("ESG", vec!["AAPL", "MSFT"], 0.4, 0.6)  // group bounds
    })
    .quick()?;
```

---

## Module Structure

```
qallocation/
├── lib.rs                # Public API re-exports
├── types.rs              # Core types, serde wrappers for nalgebra
├── builder.rs            # PortfolioBuilder fluent API
├── objectives/
│   ├── mod.rs            # ObjectiveFunction trait + factory
│   ├── mean_variance.rs
│   ├── cvar.rs
│   ├── max_diversification.rs
│   ├── entropy.rs
│   ├── max_sharpe.rs
│   ├── min_variance.rs
│   ├── max_return.rs
│   └── risk_parity.rs
├── constraints.rs        # ConstraintBuilder, ConstraintSystem, QPConstraints
├── risk.rs               # RiskModel trait + 6 implementations
├── returns.rs            # ReturnsEstimator trait + 5 implementations
├── solvers.rs            # Solver trait + 4 implementations + factory
└── analytics.rs          # PortfolioAnalytics, Diagnostics, metrics
```

---

## Benchmarking

qallocation includes benchmarks for optimization performance and solver comparison.

### Run Benchmarks

```bash
# Quick benchmark
cd qallocation/benches
./run.ps1 -Quick

# Specific benchmark
./run.ps1 -BenchName optimize_bench
./run.ps1 -BenchName solver_bench
./run.ps1 -BenchName risk_model_bench
./run.ps1 -BenchName efficient_frontier_bench

# Full benchmark with plots
./run.ps1
```

### Available Benchmarks

| Benchmark                  | Description                          |
| -------------------------- | ------------------------------------ |
| `optimize_bench`           | Full optimization pipeline timing    |
| `solver_bench`             | OSQP vs ADMM vs Interior Point vs GD |
| `risk_model_bench`         | Covariance estimation methods        |
| `efficient_frontier_bench` | Frontier generation at scale         |

---

## Feature Flags

```toml
# Minimal (no optional features)
qallocation = { version = "0.1", default-features = false }

# Default (std only)
qallocation = "0.1"

# With OSQP solver (recommended for production)
qallocation = { version = "0.1", features = ["osqp"] }

# With serialization
qallocation = { version = "0.1", features = ["serde"] }

# Full features
qallocation = { version = "0.1", features = ["osqp", "serde"] }
```

---

## Testing

```bash
# Run all tests
cargo test -p qallocation

# Run with OSQP feature
cargo test -p qallocation --features osqp

# Run with all features
cargo test -p qallocation --features "osqp serde"
```

---

## Documentation

- **API Documentation**: [docs.rs/qallocation](https://docs.rs/qallocation)
- **Crates.io**: [crates.io/crates/qallocation](https://crates.io/crates/qallocation)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## CLI Integration (qnt)

qallocation is fully accessible via the [qnt CLI](../qnt):

```bash
# Portfolio optimization
qnt portfolio optimize --method hrp --universe symbols.txt --data returns.parquet --output weights.json
qnt portfolio optimize --method mean_variance --risk-model sample --target-return 0.15
qnt portfolio optimize --method black_litterman --views views.yaml --prior market_cap
qnt portfolio optimize --method risk_parity --risk-budget equal

# Risk analysis
qnt portfolio risk --weights weights.json --data returns.parquet --var 0.95 --cvar 0.99
qnt portfolio risk --weights weights.json --factor-model fama_french_5

# Walk-forward backtest
qnt portfolio backtest --strategy rebalance_monthly --weights weights.json --data data.parquet

# Discrete allocation
qnt portfolio allocate --target weights.json --capital 1_000_000 --lot-size 100 --output orders.csv
```

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                          |
| --------------- | ------------------------------------------------ |
| **quantcore**   | RNG, distributions, stats, correlation           |
| **qdata**       | Market data providers, returns computation       |
| **qallocation** | Portfolio optimization, risk models (this crate) |
| **qexec**       | Backtesting optimized portfolios                 |
| **qalibrate**   | Calibrate risk model parameters                  |
| **qvizz**       | Visualization (charts, efficient frontier plots) |
| **qnt**         | CLI for optimization, risk, backtest             |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test -p qallocation --features "osqp serde"`
5. Run lints: `cargo clippy -p qallocation --features "osqp serde" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

---

## Citation

If you use qallocation in academic work, please cite:

```bibtex
@software{qallocation,
  title = {qallocation: Portfolio Optimization - Mean-Variance, Risk Parity, Black-Litterman, and Advanced Methods},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```
