# QAllocation

[![Crates.io](https://img.shields.io/crates/v/qallocation.svg)](https://crates.io/crates/qallocation)
[![Documentation](https://docs.rs/qallocation/badge.svg)](https://docs.rs/qallocation)
[![License](https://img.shields.io/crates/l/qallocation.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **QAllocation** — Portfolio optimization engine providing mean-variance, risk parity, CVaR, maximum diversification, entropy, maximum Sharpe, minimum variance, maximum return, and Black-Litterman optimization with comprehensive constraints, risk models, and solvers.

---

## Overview

QAllocation is the portfolio optimization crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides production-grade implementations of:

- **8 Objective Functions** — Mean-Variance, CVaR, Max Diversification, Entropy, Max Sharpe, Min Variance, Max Return, Risk Parity
- **Comprehensive Constraints** — Linear, box, cardinality, turnover, sector, factor exposure, transaction costs, group constraints with fluent builder
- **6 Risk Models** — Sample Covariance, Ledoit-Wolf Shrinkage, OAS, Constant Correlation, Factor Models (PCA), Robust Covariance (MCD)
- **5 Returns Estimators** — Sample Mean, CAPM, Factor Model, Black-Litterman (with views), Shrinkage (James-Stein)
- **4 Solvers** — OSQP (optional), ADMM, Interior Point, Gradient Descent with factory pattern
- **Analytics** — Risk decomposition, efficient frontier, performance metrics (Sharpe, Sortino, Calmar, Omega), diagnostics
- **Builder API** — Fluent `PortfolioBuilder` with `quick()` helper for one-liner optimization

---

## Features

| Feature | Description                                   | Default |
| ------- | --------------------------------------------- | :-----: |
| `std`   | Standard library support                      |   ✅    |
| `osqp`  | OSQP QP solver backend                        |         |
| `serde` | Serialization via serde (enables qdata/serde) |         |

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
    .returns_estimator(ReturnsEstimatorType::BlackLitterman { config: BlackLittermanConfig { views, ..Default::default() } })
    .quick()?;
```

### Custom Constraints

```rust
use qallocation::{PortfolioBuilder, ObjectiveType, ConstraintBuilder};

let weights = PortfolioBuilder::new()
    .objective(ObjectiveType::MaxSharpe)
    .constraints(|c| {
        c.long_only()
         .max_weight(0.3)
         .max_turnover(0.2)
         .sector("Tech", vec!["AAPL", "MSFT"], 0.5)
         .cardinality(10)
    })
    .quick()?;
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

## Module Structure

```
qallocation/
├── lib.rs              # Public API re-exports
├── types.rs            # Core types, serde wrappers for nalgebra
├── builder.rs          # PortfolioBuilder fluent API
├── objectives/
│   ├── mod.rs          # ObjectiveFunction trait + factory
│   ├── mean_variance.rs
│   ├── cvar.rs
│   ├── max_diversification.rs
│   ├── entropy.rs
│   ├── max_sharpe.rs
│   ├── min_variance.rs
│   ├── max_return.rs
│   └── risk_parity.rs
├── constraints.rs      # ConstraintBuilder, ConstraintSystem, QPConstraints
├── risk.rs             # RiskModel trait + 6 implementations
├── returns.rs          # ReturnsEstimator trait + 5 implementations
├── solvers.rs          # Solver trait + 4 implementations + factory
└── analytics.rs        # PortfolioAnalytics, Diagnostics, metrics
```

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

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test -p qallocation --features "osqp serde"`
5. Run lints: `cargo clippy -p qallocation --features "osqp serde" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

### Code Style

- Follow Rust standard formatting (`cargo fmt`)
- All public API must be documented (`#![warn(missing_docs)]`)
- No warnings allowed (`#![deny(warnings)]` in CI)
- Run `cargo clippy` before committing

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

---

## Citation

If you use QAllocation in academic work, please cite:

```bibtex
@software{qallocation,
  title = {QAllocation: Portfolio Optimization - Mean-Variance, Risk Parity, Black-Litterman, and Advanced Methods},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```
