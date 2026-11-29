# Quanteon

[![Build Status](https://github.com/quanteon/quanteon/workflows/CI/badge.svg)](https://github.com/quanteon/quanteon/actions/workflows/ci.yml)
[![Version](https://img.shields.io/crates/v/quanteon-core.svg)](https://crates.io/crates/quanteon-core)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Documentation](https://docs.rs/quanteon-core/badge.svg)](https://docs.rs/quanteon-core)
[![Coverage](https://img.shields.io/codecov/c/github/quanteon/quanteon)](https://codecov.io/gh/quanteon/quanteon)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Discord](https://img.shields.io/discord/1234567890?label=Discord&logo=discord&color=5865F2)](https://discord.gg/quanteon)

> **Quanteon** - A high-performance quantitative finance library in Rust for portfolio optimization, risk modeling, backtesting, and model calibration.

## Overview

Quanteon provides a comprehensive suite of tools for quantitative finance research and production systems. Built in Rust for performance, safety, and concurrency.

### Key Features

| Module | Description | Status |
|--------|-------------|--------|
| **quanteon-core** | Distributions, RNG, statistics, computation kernel | ✅ Stable |
| **quanteon-data** | Market data ingestion, time-series storage, validation | ✅ Stable |
| **quanteon-portfolio** | Mean-variance, risk parity, Black-Litterman, HRP | ✅ Stable |
| **quanteon-model-calibration** | MLE, Bayesian, MCMC parameter estimation | 🚧 Beta |
| **quanteon-backtest** | Event-driven backtest engine with execution models | 🚧 Beta |
| **quanteon-cli** | CLI for experiments, batch simulation, reports | 🚧 Beta |
| **quanteon-api** | REST/gRPC/GraphQL API with WebSocket support | 🚧 Alpha |
| **quanteon-viz** | Distribution plots, payoff diagrams, Greeks surfaces | 🚧 Alpha |

## Quickstart

### Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
quanteon-core = "0.1"
quanteon-portfolio = "0.1"
quanteon-data = "0.1"
```

Or install the CLI:

```bash
cargo install quanteon-cli
```

### Basic Portfolio Optimization

```rust
use quanteon_portfolio::{
    optimization::{OptimizationProblem, Objective, Solver},
    risk::CovarianceMatrix,
    returns::ExpectedReturns,
};
use quanteon_core::prelude::*;
use ndarray::Array2;

// Define expected returns and covariance
let mu = ExpectedReturns::from_assets(vec![0.12, 0.10, 0.08, 0.15]);
let sigma = CovarianceMatrix::from_array(Array2::from_shape_vec(
    (4, 4),
    vec![
        0.04, 0.01, 0.005, 0.02,
        0.01, 0.03, 0.003, 0.015,
        0.005, 0.003, 0.02, 0.01,
        0.02, 0.015, 0.01, 0.05,
    ],
)?);

// Build optimization problem: maximize Sharpe ratio
let problem = OptimizationProblem::new()
    .objective(Objective::MaxSharpe { risk_free_rate: 0.02 })
    .constraints(vec![
        Constraint::FullInvestment,
        Constraint::LongOnly,
    ])
    .build(mu, sigma)?;

// Solve
let solver = Solver::default();
let result = solver.solve(&problem)?;

println!("Optimal weights: {:?}", result.weights);
println!("Expected return: {:.2}%", result.expected_return * 100.0);
println!("Volatility: {:.2}%", result.volatility * 100.0);
println!("Sharpe ratio: {:.2}", result.sharpe_ratio);
```

### Risk Modeling

```rust
use quanteon_portfolio::risk::{RiskModel, SampleCovariance, LedoitWolf};
use quanteon_data::{DataProvider, YahooProvider};

// Fetch market data
let provider = YahooProvider::new();
let prices = provider.get_prices(&["AAPL", "MSFT", "GOOGL", "AMZN"], "2023-01-01", "2024-01-01").await?;

// Estimate covariance with shrinkage
let model = LedoitWolf::new();
let covariance = model.estimate(&prices)?;

// Or use sample covariance
let sample_cov = SampleCovariance::new().estimate(&prices)?;
```

### Monte Carlo Simulation

```rust
use quanteon_core::{distributions::Normal, rng::PhiloxRng, stats::*};
use rand::SeedableRng;

// Configure RNG
let mut rng = PhiloxRng::seed_from_u64(42);
let dist = Normal::new(0.0, 1.0)?;

// Generate samples
let samples: Vec<f64> = dist.sample_n(&mut rng, 1_000_000).collect();

// Compute statistics
let mean = samples.mean();
let std = samples.std();
let var_95 = samples.var(0.95);
let es_95 = samples.expected_shortfall(0.95);

println!("Mean: {:.4}, Std: {:.4}", mean, std);
println!("VaR 95%: {:.4}, ES 95%: {:.4}", var_95, es_95);
```

### Backtesting

```rust
use quanteon_backtest::{Backtest, Strategy, ExecutionModel, CommissionModel};

// Define a simple moving average crossover strategy
struct SMACrossover {
    short_window: usize,
    long_window: usize,
}

impl Strategy for SMACrossover {
    fn generate_signals(&self, data: &MarketData) -> Vec<Signal> {
        // Implementation...
    }
}

// Run backtest
let backtest = Backtest::new()
    .strategy(SMACrossover { short_window: 20, long_window: 50 })
    .data(provider.get_data("SPY", "2020-01-01", "2024-01-01").await?)
    .execution(ExecutionModel::MarketClose)
    .commission(CommissionModel::PerShare(0.005))
    .initial_capital(100_000.0)
    .run()?;

println!("Total Return: {:.2}%", backtest.metrics.total_return * 100.0);
println!("Sharpe Ratio: {:.2}", backtest.metrics.sharpe_ratio);
println!("Max Drawdown: {:.2}%", backtest.metrics.max_drawdown * 100.0);
```

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      QUANTEON ECOSYSTEM                     │
├─────────────────────────────────────────────────────────────┤
│  quanteon-cli    quanteon-api    quanteon-viz               │
├─────────────────────────────────────────────────────────────┤
│  quanteon-backtest  quanteon-model-calibration              │
├─────────────────────────────────────────────────────────────┤
│  quanteon-portfolio  quanteon-data                          │
├─────────────────────────────────────────────────────────────┤
│                    quanteon-core                            │
│         (Distributions, RNG, Statistics, Math)              │
└─────────────────────────────────────────────────────────────┘
```

## Crates

| Crate | Description | Docs |
|-------|-------------|------|
| `quanteon-core` | Core math: distributions, RNG, statistics, linear algebra | [![docs](https://docs.rs/quanteon-core/badge.svg)](https://docs.rs/quanteon-core) |
| `quanteon-data` | Market data providers, time-series storage, validation | [![docs](https://docs.rs/quanteon-data/badge.svg)](https://docs.rs/quanteon-data) |
| `quanteon-portfolio` | Portfolio optimization, risk models, allocation | [![docs](https://docs.rs/quanteon-portfolio/badge.svg)](https://docs.rs/quanteon-portfolio) |
| `quanteon-model-calibration` | Parameter estimation: MLE, Bayesian, MCMC | [![docs](https://docs.rs/quanteon-model-calibration/badge.svg)](https://docs.rs/quanteon-model-calibration) |
| `quanteon-backtest` | Event-driven backtesting engine | [![docs](https://docs.rs/quanteon-backtest/badge.svg)](https://docs.rs/quanteon-backtest) |
| `quanteon-cli` | Command-line interface | [![docs](https://docs.rs/quanteon-cli/badge.svg)](https://docs.rs/quanteon-cli) |
| `quanteon-api` | REST/gRPC/GraphQL API server | [![docs](https://docs.rs/quanteon-api/badge.svg)](https://docs.rs/quanteon-api) |
| `quanteon-viz` | Visualization components | [![docs](https://docs.rs/quanteon-viz/badge.svg)](https://docs.rs/quanteon-viz) |

## Documentation

- **API Reference**: [docs.rs/quanteon](https://docs.rs/quanteon)
- **Guides**: [docs/guides](docs/guides)
- **Examples**: [examples/](examples)
- **CHANGELOG**: [CHANGELOG.md](CHANGELOG.md)

## Contributing

We welcome contributions! Please see our [Contributing Guide](.github/CONTRIBUTING.md) for details on:

- Development setup
- Coding standards
- Testing requirements
- Pull request process
- Release process

## License

Dual-licensed under **MIT OR Apache-2.0**.

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

See [LICENSE](LICENSE) for details.

## Security

Please report security vulnerabilities privately via our [Security Policy](.github/SECURITY.md).

## Community

- **GitHub Discussions**: [github.com/quanteon/quanteon/discussions](https://github.com/quanteon/quanteon/discussions)
- **Discord**: [discord.gg/quanteon](https://discord.gg/quanteon)
- **Twitter**: [@quanteon_rs](https://twitter.com/quanteon_rs)
- **Email**: hello@quanteon.org

## Sponsors

Thanks to our sponsors! [Become a sponsor](https://github.com/sponsors/quanteon).

---

*Built with ❤️ by the Quanteon team and contributors.*