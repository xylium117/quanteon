# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.4] - 2026-12-02

### Fixed

- Replaced Abramowitz & Stegun `erf` approximation in `stats::distributions::Normal::cdf` with `libm::erf` for full `f64` precision
- Fixed Region 2 tail scale factor in `stats::distributions::Normal::quantile`
- Added `buffer_pos` to `ChaChaState` so `ChaCha8` and `ChaCha12` state serialization restores exact buffered stream position
- Cleaned up unused imports, unused test variables, and dead-code warnings across `compute` and `tests`

## [0.2.3] - 2026-11-30

### Fixed

- Fix compilation error in `rng::seed::Seed::from_entropy()` on Linux/macOS
  - Variable naming bug: `_bytes` → `bytes` (was unused due to underscore prefix)
  - Missing `use std::io::Read;` import for `File::read_exact()` calls
- Fix compilation error in `EntropySource` impl for `SystemEntropy`
  - Added missing `use std::io::Read;` for `read_exact()` on Linux/macOS

## [0.2.2] - 2026-11-29

### Changed

- Removed CI badge from README

## [0.2.1] - 2026-11-29

### Added

- Added MIT LICENSE
- Added CHANGELOG.md
- Added README.md

## [0.2.0] - 2026-11-29

### Added

- **RNG Module**: Complete random number generation suite
  - `Pcg64` — PCG64 with 128-bit state, jump-ahead, stream splitting
  - `XorShift64Star` — XorShift64* with fast generation
  - `SplitMix64` — SplitMix64 for high-quality seeding
  - `ChaCha8` / `ChaCha12` — ChaCha reduced-round variants
  - `Philox4x32` / `Philox4x64` — Counter-based Philox RNGs
  - Stream splitting and jump-ahead functionality for parallel execution
  - Deterministic entropy source for reproducible seeding

- **Distributions Module**: Comprehensive probability distributions
  - Continuous: Normal, Gamma, Beta, Exponential, Uniform
  - Discrete: Poisson, Binomial
  - Full API: sampling, PDF, CDF, quantile (inverse CDF)
  - Parameter validation with descriptive errors

- **Statistics Module** (feature-gated `stats`):
  - Descriptive: mean, variance, std dev, quantiles, IQR, MAD, CV, skewness, kurtosis
  - Correlation: Pearson, Spearman, Kendall tau-b (with tie correction)
  - Hypothesis tests: one/two-sample t-tests (equal/unequal variance), KS tests
  - Effect sizes: Cohen's d, Hedge's g
  - Online algorithms: Welford (variance), Kahan (summation), online correlation

- **Compute Module**: Monte Carlo and analytical pricing
  - Monte Carlo engine with configurable paths, seeds, variance reduction
  - Variance reduction: Antithetic, Control Variates, Importance Sampling, Stratification, Latin Hypercube
  - Quasi-Monte Carlo: Sobol, Halton, Niederreiter sequences
  - Analytical pricing: Black-Scholes, Asian, Barrier, Lookback, Binary, Cliquet options
  - GBM path simulation with drift/diffusion

- **Benchmark Suite**: Four comprehensive Criterion benchmarks
  - `rng_bench` — RNG throughput, sampling, serialization, jump-ahead
  - `distribution_bench` — All distribution operations
  - `stats_bench` — Statistics, correlation, hypothesis tests, online algorithms
  - `compute_bench` — Monte Carlo engine, GBM, variance reduction, analytical pricing
  - Visual PowerShell runner (`benches/run.ps1`) with progress bars, colored output

- **Documentation**: Complete API documentation for all public items (398+ items documented)

### Changed

- **MSRV**: Updated to Rust 1.75+
- **Edition**: Updated to Rust 2024
- **License**: MIT
- **Repository**: https://github.com/xylium117/quanteon
- **Keywords**: quantitative, finance, statistics, distributions, monte-carlo

### Fixed

- Kendall's tau-b tie handling bug (incorrect tie counting for pairs tied on both variables)
- All 398+ compiler warnings resolved (missing docs, dead code, unused variables/imports)
- Non-snake_case variable names (e.g., `dFdS` → `d_fd_s`)

### Infrastructure

- GitHub Actions CI/CD pipeline (test, lint, docs, security, bench, container, WASM)
- Automated crate publishing workflow
- Dependabot, Renovate, auto-merge, labeler, stale bot
- CODEOWNERS, PR templates, issue templates, security policy

## [0.1.0] - 2024-XX-XX

### Added

- Initial release
- Core RNG implementations
- Basic distributions
- Preliminary Monte Carlo framework

---

## Release Process

Releases are automated via GitHub Actions:

1. Version bump in `Cargo.toml`
2. Update `CHANGELOG.md`
3. Create git tag: `git tag v0.2.0`
4. Push tag: `git push origin v0.2.0`
5. GitHub Actions `release.yml` triggers:
   - Runs full CI matrix
   - Creates GitHub Release with artifacts
   - Calls `publish-crates.yml` to publish to crates.io
   - Deploys documentation to docs.rs

See [GitHub Actions workflows](../.github/workflows/) for details.
