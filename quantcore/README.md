# quantcore

[![Crates.io](https://img.shields.io/crates/v/quantcore.svg)](https://crates.io/crates/quantcore)
[![Documentation](https://docs.rs/quantcore/badge.svg)](https://docs.rs/quantcore)
[![License](https://img.shields.io/crates/l/quantcore.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **quantcore** — Foundational quantitative finance engine: 7 RNG algorithms (PCG64, XorShift64*, SplitMix64, ChaCha8/12, Philox4x32/4x64) with jump-ahead/stream-splitting, 9 probability distributions (Normal, Gamma, Beta, Exponential, Uniform, Poisson, Binomial) with sampling/PDF/CDF/quantile, statistical computation (descriptive, correlation, hypothesis testing, online algorithms), Monte Carlo engine with 5 variance reduction methods and quasi-Monte Carlo (Sobol, Halton, Niederreiter), and analytical pricing for 6 option types (Black-Scholes, Asian, Barrier, Lookback, Binary, Cliquet).

---

## Overview

**quantcore** is the foundational computation crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides production-grade implementations of:

- **Random Number Generators** — Multiple algorithms (PCG64, XorShift64\*, SplitMix64, ChaCha8/12, Philox4x32/4x64) with jump-ahead and stream splitting
- **Probability Distributions** — Continuous (Normal, Gamma, Beta, Exponential, Uniform) and Discrete (Poisson, Binomial) with sampling, PDF, CDF, and quantile functions
- **Statistical Computation** — Descriptive statistics, correlation (Pearson, Spearman, Kendall), hypothesis testing (t-tests, KS tests), online algorithms (Welford, Kahan)
- **Monte Carlo Engine** — Variance reduction (antithetic, control variates, importance sampling, stratification, Latin Hypercube), quasi-Monte Carlo (Sobol, Halton, Niederreiter)
- **Analytical Pricing** — Black-Scholes, Asian, Barrier, Lookback, Binary, Cliquet options

---

## Features

| Feature | Description                               | Default |
| ------- | ----------------------------------------- | :-----: |
| `std`   | Standard library support                  |   ✅    |
| `serde` | Serialization/deserialization via `serde` |         |
| `rayon` | Parallel execution via Rayon              |         |
| `stats` | Statistical computation module (opt-in)   |         |

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
quantcore = { version = "0.2", features = ["stats", "serde", "rayon"] }
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### Random Number Generation

```rust
use quantcore::rng::{Pcg64, RngCore, SeedableRng};

// Create a seeded RNG
let mut rng = Pcg64::seed_from_u64(42);

// Generate random numbers
let u64_val: u64 = rng.next_u64();
let f64_val: f64 = rng.random();
let vec_f64: Vec<f64> = (0..1000).map(|_| rng.random()).collect();

// Jump ahead for parallel streams
let mut rng2 = rng.clone();
rng2.jump(); // Advance by 2^64 steps
```

### Probability Distributions

```rust
use quantcore::distributions::{Normal, Distribution, ContinuousDistribution};

// Normal distribution
let normal = Normal::new(0.0, 1.0).unwrap();

// Sample
let sample: f64 = normal.sample(&mut rng);
let samples: Vec<f64> = normal.sample_n(&mut rng, 1000);

// PDF, CDF, Quantile
let pdf = normal.pdf(0.0);       // ~0.399
let cdf = normal.cdf(1.96);      // ~0.975
let quantile = normal.quantile(0.975).unwrap(); // ~1.96
```

### Statistical Computation (requires `stats` feature)

```rust
use quantcore::stats::{descriptive, correlation, hypothesis};

let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];

// Descriptive statistics
let mean = descriptive::mean(&data);           // 5.5
let var = descriptive::variance(&data);        // 9.166...
let (q1, median, q3) = descriptive::quartiles(&data).unwrap();

// Correlation
let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
let y = vec![2.0, 4.0, 6.0, 8.0, 10.0];
let pearson = correlation::pearson(&x, &y);    // 1.0
let spearman = correlation::spearman(&x, &y);  // 1.0
let kendall = correlation::kendall_tau_b(&x, &y).unwrap(); // 1.0

// Hypothesis testing
let sample1 = vec![1.0, 2.0, 3.0, 4.0, 5.0];
let sample2 = vec![2.0, 3.0, 4.0, 5.0, 6.0];
let result = hypothesis::t_test_two_sample(&sample1, &sample2, true, hypothesis::Alternative::TwoSided);
println!("t = {:.4}, p = {:.4}", result.statistic, result.p_value);
```

### Monte Carlo Simulation

```rust
use quantcore::compute::{MonteCarloEngine, MonteCarloConfig, VarianceReductionMethod};
use quantcore::rng::Pcg64;

let config = MonteCarloConfig::new()
    .with_paths(100_000)
    .with_variance_reduction(VarianceReductionMethod::Antithetic)
    .with_seed(42);

let engine = MonteCarloEngine::new(config);
let result = engine.run(|rng, path| {
    // Your path-dependent payoff logic here
    // e.g., Geometric Brownian Motion path simulation
    Ok(payoff)
})?;

println!("Price: {:.4} ± {:.4}", result.mean, result.std_error);
```

### Analytical Option Pricing

```rust
use quantcore::compute::analytical::{black_scholes, OptionType};

let price = black_scholes(
    OptionType::Call,
    100.0,   // spot
    100.0,   // strike
    1.0,     // time to expiry (years)
    0.05,    // risk-free rate
    0.2,     // volatility
    0.0      // dividend yield
);

println!("Call price: {:.4}", price);
```

---

## Module Structure

```
quantcore/
├── rng/                    # Random Number Generators
│   ├── Pcg64               # PCG64 (default, recommended)
│   ├── XorShift64Star      # XorShift64*
│   ├── SplitMix64          # SplitMix64
│   ├── ChaCha8 / ChaCha12  # ChaCha reduced rounds
│   ├── Philox4x32 / Philox4x64  # Philox counter-based
│   └── streams             # Stream splitting, jump-ahead
│
├── distributions/          # Probability Distributions
│   ├── continuous/         # Normal, Gamma, Beta, Exponential, Uniform
│   ├── discrete/           # Poisson, Binomial
│   ├── params/             # Parameter validation
│   └── traits/             # Distribution, ContinuousDistribution, DiscreteDistribution
│
├── stats/ (feature = "stats")
│   ├── descriptive/        # Mean, variance, quantiles, IQR, MAD, CV, skewness, kurtosis
│   ├── correlation/        # Pearson, Spearman, Kendall tau-b
│   ├── hypothesis/         # t-tests, KS tests, effect sizes
│   ├── online/             # Welford, Kahan, online correlation
│   └── traits/             # Statistical computation traits
│
└── compute/                # Monte Carlo & Analytical Pricing
    ├── monte_carlo/        # Engine, sampling, variance reduction, statistics
    ├── analytical/         # Black-Scholes, Asian, Barrier, Lookback, Binary, Cliquet
    ├── config/             # Configuration structures
    └── traits/             # Payoff, PathSimulator, Pricer
```

---

## Benchmarking

quantcore includes comprehensive benchmarks using Criterion.rs with custom runners.

### Run Benchmarks

```bash
# Quick benchmark (all benches)
cd quantcore/benches
./run.ps1 -Quick

# Specific benchmark
./run.ps1 -BenchName rng_bench
./run.ps1 -BenchName distribution_bench
./run.ps1 -BenchName stats_bench -Features stats
./run.ps1 -BenchName compute_bench

# Full benchmark with plots
./run.ps1
```

### Available Benchmarks

| Benchmark            | Description                                                           |
| -------------------- | --------------------------------------------------------------------- |
| `rng_bench`          | RNG throughput, sampling, serialization, jump-ahead                   |
| `distribution_bench` | Sampling, PDF/CDF/quantile for all distributions                      |
| `stats_bench`        | Descriptive stats, correlation, hypothesis tests, online algorithms   |
| `compute_bench`      | Monte Carlo engine, GBM paths, variance reduction, analytical pricing |

---

## Feature Flags

```toml
# Minimal (no std, no alloc)
quantcore = { version = "0.2", default-features = false }

# Standard library (default)
quantcore = "0.2"

# With statistics module
quantcore = { version = "0.2", features = ["stats"] }

# With serialization
quantcore = { version = "0.2", features = ["serde"] }

# With parallel execution
quantcore = { version = "0.2", features = ["rayon"] }

# Full features
quantcore = { version = "0.2", features = ["stats", "serde", "rayon"] }
```

---

## Testing

```bash
# Run all tests
cargo test --features stats

# Run with specific features
cargo test --features "stats serde rayon"

# Run property-based tests
cargo test --features stats proptest
```

---

## Documentation

- **API Documentation**: [docs.rs/quantcore](https://docs.rs/quantcore)
- **Crates.io**: [crates.io/crates/quantcore](https://crates.io/crates/quantcore)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                                       |
| --------------- | ------------------------------------------------------------- |
| **quantcore**   | RNG, distributions, stats, Monte Carlo (this crate)           |
| **qdata**       | Market data providers, time-series storage, validation        |
| **qallocation** | Portfolio optimization, risk models, returns estimation       |
| **qexec**       | Event-driven backtesting, execution models, transaction costs |
| **qalibrate**   | Model calibration, parameter estimation, Bayesian inference   |
| **qvizz**       | Visualization (charts, plots, dashboards)                     |
| **qnt**         | CLI for all Quanteon functionality                            |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test --features "stats serde rayon"`
5. Run lints: `cargo clippy --features "stats serde rayon" -- -D warnings`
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

If you use quantcore in academic work, please cite:

```bibtex
@software{quantcore,
  title = {quantcore: Probability Distributions, Monte Carlo, and Statistical Computation},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.2.0}
}
```
