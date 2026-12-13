# quantcore

Core quantitative computing, stochastic calculus, tail risk, sensitivity analysis, GPU-compatible compute kernels, and frontier research library for the Quanteon Rust ecosystem.

## Modules

- **`rng`**: Deterministic, seedable PRNGs (`PCG64`, `ChaCha`, `Philox`, `SplitMix`, `Xorshift`) with independent parallel streams.
- **`distributions`**: Continuous and discrete probability distributions with PDF, CDF, quantile, and moment methods.
- **`stats`** *(feature = `"stats"`)*: Descriptive statistics, correlations, hypothesis tests (Kolmogorov–Smirnov, Student's t-test).
- **`compute`**:
  - Monte Carlo & Quasi-Monte Carlo (`Sobol`, `Halton`, `LHS`, `Stratified`, `Antithetic`, `Control Variates`, `Importance Sampling`).
  - Analytical & exotic option pricers (European, Asian, Barrier, Cliquet, Lookback/Binary).
  - **`compute::aad`**: Tape-based reverse-mode Adjoint Algorithmic Differentiation (`Tape`, `AdVar`, `black_scholes_call_aad`).
  - **`compute::sde`**: Exact GBM, exact non-central $\chi^2$ CIR, Broadie–Kaya Heston, and Cholesky fractional Brownian motion (`sample_fbm_cholesky`).
  - **`compute::gpu`**: Embedded WGSL compute shaders (`RNG_SHADER_WGSL`, `PATHGEN_SHADER_WGSL`, `REDUCE_SHADER_WGSL`), pluggable `GpuBackend` trait, and deterministic Rayon/CPU fallback (`GpuExecutor`).
- **`risk`**: Historical, Parametric, Cornish–Fisher, and Bootstrap VaR; Historical CVaR (Expected Shortfall); Hill tail-index estimator; Peaks-Over-Threshold GPD fitting.
- **`sensitivity`**: Sobol–Saltelli global sensitivity indices (`S_i`, `S_Ti`) and One-At-A-Time Tornado analysis.
- **`advanced`**: Spectral-Markovian Rough Bergomi ($O(MN)$ Laplace lift), Truncated Chen Path Signatures & Signature-Kernel MMD, 1D Spectral Fourier Neural Operator (FNO), Martingale Neural SDE, Trotter–Suzuki Simulated Quantum Annealing (QUBO) & MPS Tensor-Train contractions, NOTEARS DAG acyclicity, Double/Debiased ML, and Pearl `do`-calculus.

## Usage

```toml
[dependencies]
quantcore = { version = "0.2.5", features = ["serde", "rayon", "stats"] }
```

```rust
use quantcore::compute::aad::black_scholes_call_aad;
use quantcore::compute::gpu::GpuExecutor;

let greeks = black_scholes_call_aad(100.0, 100.0, 0.05, 0.20, 1.0);
println!("Call price: {:.4}, Delta: {:.4}", greeks.price, greeks.delta);

let res = GpuExecutor::default().run_gbm_monte_carlo(50_000, 100.0, 0.05, 0.20, 1.0, 42);
println!("MC Mean: {:.4} ({:.2} ms)", res.mean, res.elapsed_ms);
```

## Testing & Benchmarks

```bash
cargo test -p quantcore --all-features
cargo bench -p quantcore --bench advanced_bench --features bench
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.
