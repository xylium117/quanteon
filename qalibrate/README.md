# qalibrate

[![Crates.io](https://img.shields.io/crates/v/qalibrate.svg)](https://crates.io/crates/qalibrate)
[![Documentation](https://docs.rs/qalibrate/badge.svg)](https://docs.rs/qalibrate)
[![License](https://img.shields.io/crates/l/qalibrate.svg)](https://opensource.org/licenses/MIT)
[![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2024-blue.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Dependencies](https://deps.rs/repo/github/xylium117/quanteon/status.svg)](https://deps.rs/repo/github/xylium117/quanteon)

> **qalibrate** — Production-grade model calibration & statistical inference: core framework (`CalibrationProblem`, `ParameterSpace`, bijective transforms Identity/Log/Logit/Softplus, 6 capability traits), MLE engine (BFGS/L-BFGS/Nelder-Mead, finite-diff gradients/Hessians, gradient checker, EM, profile likelihood, Fisher/sandwich covariance, multi-start), Bayesian inference (multi-chain NUTS with dual averaging, HMC, ADVI, quantcore priors, split R-hat, bulk/tail ESS, HDI, MCSE, PPC), 21 financial models (5 volatility: GARCH/EGARCH/GJR/FIGARCH/HAR-RV; 5 stochastic vol: Heston/Bates/SABR/3-2/Rough; 2 jump: Merton/Kou; 4 term structure: Nelson-Siegel/Svensson/SmithWilson/HJM; 6 copulas: Gaussian/Student-t/Clayton/Gumbel/Frank/Vine), diagnostics (convergence, residuals ACF/Ljung-Box/Jarque-Bera/ARCH-LM, AIC/AICc/BIC/DIC/WAIC/PSIS-LOO, Hessian conditioning, sensitivity, JSON/CSV/qvizz reports).

---

## Overview

**qalibrate** is the model calibration crate of the [Quanteon](https://github.com/xylium117/quanteon) quantitative finance ecosystem. It provides production-grade implementations of:

- **Core Framework** — `CalibrationProblem`, `ParameterSpace`, smooth bijective transforms (`Identity`, `Log`, `Logit`, `Softplus`), capability traits (`LikelihoodModel`, `ConditionalVarianceModel`, `CharacteristicFunctionModel`, `PricingModel`, `SimulationModel`, `MomentModel`)
- **MLE Engine** — BFGS/L-BFGS & Nelder-Mead over unconstrained space, central finite-difference gradients & Hessians, gradient checker, EM runner, 1D profile likelihood, observed Fisher & sandwich covariance, parallel multi-start
- **Bayesian Inference** — Multi-chain NUTS (dual averaging + mass matrix adaptation), HMC, Mean-Field ADVI, `quantcore` priors, split R-hat, bulk/tail ESS, HDI, MCSE, posterior predictive checks
- **Financial Models** —
  - Volatility: `Garch11`, `Egarch11`, `GjrGarch11`, `Figarch`, `HarRv`
  - Stochastic Volatility: `HestonModel`, `BatesModel`, `SabrModel`, `ThreeHalvesModel`, `RoughVolatilityModel`
  - Jump Diffusion: `MertonJumpDiffusion`, `KouJumpDiffusion`
  - Term Structure: `NelsonSiegelModel`, `SvenssonModel`, `SmithWilsonModel`, `HjmModel`
  - Copulas: `GaussianCopula`, `StudentTCopula`, `ClaytonCopula`, `GumbelCopula`, `FrankCopula`, `VineCopula`
- **Diagnostics** — Convergence, residual ACF/Ljung-Box/Jarque-Bera/ARCH-LM, AIC/AICc/BIC/DIC/WAIC/PSIS-LOO, Hessian conditioning, local sensitivity, JSON/CSV reports, and `qvizz` visualization payloads

---

## Features

| Feature | Description                  | Default |
| ------- | ---------------------------- | :-----: |
| `std`   | Standard library support     |   ✅    |
| `serde` | Serialization via serde      |         |
| `rayon` | Parallel execution via Rayon |         |

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
qalibrate = { version = "0.1", features = ["serde", "rayon"] }
```

**Minimum Supported Rust Version (MSRV):** 1.75+

---

## Quick Start

### MLE Estimation (GARCH(1,1))

```rust
use std::sync::Arc;
use qalibrate::{CalibrationData, CalibrationProblem, MLEEstimator};
use qalibrate::models::Garch11;

let model = Arc::new(Garch11);
let data = CalibrationData::univariate(vec![0.01, -0.02, 0.015, -0.008, 0.012]);
let problem = CalibrationProblem::new(model, data)?;
let result = MLEEstimator::new().estimate(&problem)?;

println!("Parameters: {:?}", result.parameters);
println!("Log-likelihood: {:.4}", result.log_likelihood);
println!("AIC: {:.4}", result.aic);
```

### Bayesian Calibration (Heston Model)

```rust
use qalibrate::{CalibrationData, CalibrationProblem, NUTSEstimator, Prior};
use qalibrate::models::HestonModel;
use quantcore::distributions::{Normal, Gamma};

// Define priors for Heston parameters
let priors = vec![
    Prior::Normal(Normal::new(0.04, 0.02).unwrap()),   // theta (long-run variance)
    Prior::Normal(Normal::new(2.0, 1.0).unwrap()),      // kappa (mean reversion)
    Prior::Gamma(Gamma::new(2.0, 1.0).unwrap()),        // sigma_vol (vol of vol)
    Prior::Normal(Normal::new(-0.5, 0.3).unwrap()),     // rho (correlation)
    Prior::Normal(Normal::new(0.04, 0.02).unwrap()),    // v0 (initial variance)
];

let model = Arc::new(HestonModel);
let data = CalibrationData::options(options_data);
let problem = CalibrationProblem::new(model, data)?.with_priors(priors);

let result = NUTSEstimator::new()
    .chains(4)
    .draws(2000)
    .warmup(1000)
    .estimate(&problem)?;

println!("Posterior mean: {:?}", result.posterior_mean());
println!("R-hat: {:?}", result.rhat());
```

### Posterior Predictive Checks

```rust
use qalibrate::diagnostics::PosteriorPredictive;

let ppc = PosteriorPredictive::new(&result)
    .n_simulations(1000)
    .run()?;

println!("PPC p-value: {:.4}", ppc.p_value());
ppc.plot("ppc_plot.svg")?;  // requires qvizz
```

---

## Core Components

### Calibration Problem

```rust
use qalibrate::{CalibrationData, CalibrationProblem, ParameterSpace, Transform};

// Define parameter space with transforms
let space = ParameterSpace::new()
    .add("theta", Transform::Log, 0.001..1.0)
    .add("kappa", Transform::Log, 0.1..10.0)
    .add("rho", Transform::Logit, -0.99..0.99)
    .add("sigma", Transform::Log, 0.01..2.0);

let problem = CalibrationProblem::new(model, data)?
    .with_parameter_space(space);
```

### MLE Estimator Options

```rust
use qalibrate::{MLEEstimator, OptimMethod, GradientConfig};

let estimator = MLEEstimator::new()
    .method(OptimMethod::LBFGS)        // or NelderMead
    .gradient(GradientConfig::CentralDiff { eps: 1e-6 })
    .multi_start(10)                   // parallel multi-start
    .profile_likelihood(true);         // 1D profile likelihood
```

### Bayesian Estimator Options

```rust
use qalibrate::{NUTSEstimator, HMCConfig, ADVIConfig};

let nuts = NUTSEstimator::new()
    .chains(4)
    .draws(2000)
    .warmup(1000)
    .target_accept(0.8)
    .max_tree_depth(10);

let hmc = HMCConfig::new()
    .step_size(0.01)
    .n_steps(10)
    .mass_matrix(MassMatrix::Diagonal);

let advi = ADVIConfig::new()
    .iterations(10000)
    .samples(1000)
    .learning_rate(0.01);
```

---

## Financial Models

### Volatility Models

| Model        | Parameters       | Description                      |
| ------------ | ---------------- | -------------------------------- |
| `Garch11`    | ω, α, β          | Standard GARCH(1,1)              |
| `Egarch11`   | ω, α, β, γ       | Exponential GARCH with leverage  |
| `GjrGarch11` | ω, α, β, γ       | Glosten-Jagannathan-Runkle GARCH |
| `Figarch`    | ω, d, β          | Fractionally Integrated GARCH    |
| `HarRv`      | c, β_d, β_w, β_m | Heterogeneous Autoregressive RV  |

### Stochastic Volatility Models

| Model                  | Parameters           | Description              |
| ---------------------- | -------------------- | ------------------------ |
| `HestonModel`          | κ, θ, σ, ρ, v₀       | Classic Heston (1993)    |
| `BatesModel`           | Heston + λ, μ_j, σ_j | Heston with Merton jumps |
| `SabrModel`            | α, β, ρ, ν           | SABR (Hagan et al. 2002) |
| `ThreeHalvesModel`     | κ, θ, σ, v₀          | 3/2 model (no leverage)  |
| `RoughVolatilityModel` | H, η, v₀             | Rough volatility (fBM)   |

### Jump Diffusion Models

| Model                 | Parameters   | Description              |
| --------------------- | ------------ | ------------------------ |
| `MertonJumpDiffusion` | λ, μ_j, σ_j  | Normal jump sizes        |
| `KouJumpDiffusion`    | λ, p, η₁, η₂ | Double-exponential jumps |

### Term Structure Models

| Model               | Parameters             | Description                |
| ------------------- | ---------------------- | -------------------------- |
| `NelsonSiegelModel` | β₀, β₁, β₂, τ          | 3-factor Nelson-Siegel     |
| `SvenssonModel`     | β₀, β₁, β₂, β₃, τ₁, τ₂ | 4-factor Svensson          |
| `SmithWilsonModel`  | α, ufr, LLP            | Smith-Wilson extrapolation |
| `HjmModel`          | vol surface            | Heath-Jarrow-Morton        |

### Copula Models

| Model            | Parameters   | Description               |
| ---------------- | ------------ | ------------------------- |
| `GaussianCopula` | ρ matrix     | Gaussian copula           |
| `StudentTCopula` | ρ matrix, ν  | Student-t copula          |
| `ClaytonCopula`  | θ            | Clayton (lower tail dep.) |
| `GumbelCopula`   | θ            | Gumbel (upper tail dep.)  |
| `FrankCopula`    | θ            | Frank (symmetric)         |
| `VineCopula`     | pair-copulas | Regular vine (R-vine)     |

---

## Diagnostics

### Convergence Diagnostics

```rust
use qalibrate::diagnostics::{ConvergenceDiagnostics, split_rhat, ess_bulk, ess_tail};

let diag = ConvergenceDiagnostics::new(&chains);
println!("Split R-hat: {:.4}", split_rhat(&chains));
println!("Bulk ESS: {:.0}", ess_bulk(&chains));
println!("Tail ESS: {:.0}", ess_tail(&chains));
```

### Information Criteria

```rust
use qalibrate::diagnostics::{AIC, AICc, BIC, DIC, WAIC, PSISLOO};

let aic = AIC::compute(&result);
let bic = BIC::compute(&result);
let waic = WAIC::compute(&result);
let loo = PSISLOO::compute(&result);
```

### Residual Diagnostics

```rust
use qalibrate::diagnostics::{ResidualDiagnostics, LjungBox, JarqueBera, ARCHLM};

let res = ResidualDiagnostics::new(&residuals);
println!("Ljung-Box: {:.4}", LjungBox::test(&residuals, 10));
println!("Jarque-Bera: {:.4}", JarqueBera::test(&residuals));
println!("ARCH-LM: {:.4}", ARCHLM::test(&residuals, 5));
```

### Export Reports

```rust
use qalibrate::reports::{ReportConfig, ExportFormat};

let config = ReportConfig::new()
    .format(ExportFormat::JSON)
    .include_chains(true)
    .include_diagnostics(true)
    .include_ppc(true);

result.export("calibration_report.json", &config)?;
```

---

## Module Structure

```
qalibrate/
├── lib.rs                # Public API re-exports
├── problem/              # CalibrationProblem, ParameterSpace, Transforms
├── estimators/
│   ├── mle/              # MLEEstimator, BFGS, LBFGS, NelderMead, GradientChecker
│   ├── bayesian/         # NUTS, HMC, ADVI, Priors, MCMC chains
│   └── moment/           # Method of Moments, GMM
├── models/               # Financial models (vol, SV, jumps, term structure, copulas)
├── diagnostics/          # Convergence, residuals, information criteria, PPC
├── reports/              # JSON/CSV/HTML report generation
└── visualization/        # qvizz payload generation
```

---

## Feature Flags

```toml
# Minimal (no optional features)
qalibrate = { version = "0.1", default-features = false }

# Default (std only)
qalibrate = "0.1"

# With serialization
qalibrate = { version = "0.1", features = ["serde"] }

# With parallel execution
qalibrate = { version = "0.1", features = ["rayon"] }

# Full features
qalibrate = { version = "0.1", features = ["serde", "rayon"] }
```

---

## Testing

```bash
# Run all tests
cargo test -p qalibrate

# Run with all features
cargo test -p qalibrate --features "serde rayon"
```

---

## Documentation

- **API Documentation**: [docs.rs/qalibrate](https://docs.rs/qalibrate)
- **Crates.io**: [crates.io/crates/qalibrate](https://crates.io/crates/qalibrate)
- **Repository**: [github.com/xylium117/quanteon](https://github.com/xylium117/quanteon)

---

## CLI Integration (qnt)

qalibrate is fully accessible via the [qnt CLI](../qnt):

```bash
# Parameter estimation
qnt calibration estimate --model heston --data spx_options.parquet --method mle
qnt calibration estimate --model garch --data returns.csv --method moments

# Bayesian calibration
qnt calibration bayesian --model heston --data spx_options.parquet --prior prior.yaml --chains 4 --draws 2000
qnt calibration diagnose --chains chains.nc --rhat 1.01 --ess 400
qnt calibration simulate --posterior posterior.nc --n 1000 --output predictive.nc
```

---

## Integration with Quanteon Ecosystem

| Crate           | Purpose                                                     |
| --------------- | ----------------------------------------------------------- |
| **quantcore**   | RNG, distributions, stats, priors                           |
| **qdata**       | Market data providers, option chain data                    |
| **qallocation** | Portfolio optimization, risk models                         |
| **qexec**       | Backtesting calibrated strategies                           |
| **qalibrate**   | Model calibration, parameter estimation (this crate)        |
| **qvizz**       | Visualization (convergence plots, posterior densities, PPC) |
| **qnt**         | CLI for calibration, diagnostics, simulation                |

---

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests: `cargo test -p qalibrate --features "serde rayon"`
5. Run lints: `cargo clippy -p qalibrate --features "serde rayon" -- -D warnings`
6. Format: `cargo fmt --check`
7. Submit a PR

---

## License

Licensed under the **MIT License** — see [LICENSE](LICENSE) for details.

---

## Citation

If you use qalibrate in academic work, please cite:

```bibtex
@software{qalibrate,
  title = {qalibrate: Quantitative Model Calibration, Parameter Estimation, and Statistical Inference},
  author = {Ayushman Sarkar},
  year = {2026},
  url = {https://github.com/xylium117/quanteon},
  version = {0.1.0}
}
```
