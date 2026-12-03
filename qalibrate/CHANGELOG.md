# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-02

### Added

- **Core Calibration Framework**: `CalibrationProblem`, `ParameterSpace`, bijective transforms (`Identity`, `Log`, `Logit`, `Softplus`), capability traits (`LikelihoodModel`, `ConditionalVarianceModel`, `CharacteristicFunctionModel`, `PricingModel`, `SimulationModel`, `MomentModel`)
- **MLE Engine**: BFGS/L-BFGS & Nelder-Mead over unconstrained space, central finite-difference gradients & Hessians, gradient checker, EM runner, 1D profile likelihood, observed Fisher & sandwich covariance, parallel multi-start
- **Bayesian Inference**: Multi-chain NUTS (dual averaging + mass matrix adaptation), HMC, Mean-Field ADVI, `quantcore` priors, split R-hat, bulk/tail ESS, HDI, MCSE, posterior predictive checks
- **Financial Models**:
  - Volatility: `Garch11`, `Egarch11`, `GjrGarch11`, `Figarch`, `HarRv`
  - Stochastic Volatility: `HestonModel`, `BatesModel`, `SabrModel`, `ThreeHalvesModel`, `RoughVolatilityModel`
  - Jump Diffusion: `MertonJumpDiffusion`, `KouJumpDiffusion`
  - Term Structure: `NelsonSiegelModel`, `SvenssonModel`, `SmithWilsonModel`, `HjmModel`
  - Copulas: `GaussianCopula`, `StudentTCopula`, `ClaytonCopula`, `GumbelCopula`, `FrankCopula`, `VineCopula`
- **Diagnostics**: Convergence, residual ACF/Ljung-Box/Jarque-Bera/ARCH-LM, AIC/AICc/BIC/DIC/WAIC/PSIS-LOO, Hessian conditioning, local sensitivity, JSON/CSV reports, and `qvizz` visualization payloads

### Dependencies

- `quantcore` 0.2.4 (RNG, distributions, stats)
- `nalgebra` (linear algebra)
- `rand`, `rand_distr` (random sampling)
- `serde` (serialization, feature-gated)
- `rayon` (parallel execution, feature-gated)
- `thiserror`, `anyhow` (error handling)
- `tracing` (logging)

### Infrastructure

- MSRV: Rust 1.75+
- Edition: 2024
- License: MIT
- Repository: https://github.com/xylium117/quanteon
