# qalibrate

Statistical and stochastic model calibration, Maximum Likelihood Estimation (MLE), Bayesian MCMC inference, and diagnostics engine for the Quanteon Rust ecosystem.

## Capabilities

- **Problem Formulation (`problem`, `parameters`)**: Typed parameter spaces, bounds, constraints, transforms, prior specifications, and market observation containers.
- **Estimators (`estimators`)**: `MLEEstimator` *(feature = `"mle"`)* and `BayesianEstimator` / `BayesianSampler` *(feature = `"bayesian"`)*.
- **Optimization (`optimization`)**: Global and local numerical solvers configured via `OptimizationConfig` and `SolverKind`.
- **Models & Diagnostics (`models`, `diagnostics`, `results`)**: Stochastic volatility and econometric models, convergence diagnostics, information criteria (AIC/BIC), and posterior summaries.

## Usage

```toml
[dependencies]
qalibrate = { version = "0.1.1", features = ["mle", "bayesian", "models"] }
```

## Testing

```bash
cargo test -p qalibrate --all-features
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.
