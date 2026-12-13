# qallocation

Pure-Rust portfolio optimization, risk modeling, and option Greeks library for the Quanteon ecosystem (zero C/C++ FFI solver dependencies).

## Capabilities

- **Objectives (`objectives`)**: Mean–Variance, Minimum Variance, Maximum Return, Maximum Sharpe, Rockafellar–Uryasev CVaR, Risk Parity (ERC), Maximum Diversification, and Entropy Regularization.
- **Pure-Rust Solvers (`solvers`)**: ADMM, Interior-Point, and Projected Gradient Descent (`ADMMSolver`, `InteriorPointSolver`, `GradientDescentSolver`).
- **Risk & Return Estimators (`risk`, `returns`)**: Sample, Ledoit–Wolf, OAS, Robust Covariance, Factor Risk Models, and Black–Litterman expected returns.
- **Advanced Allocation**:
  - **`graph`**: Hierarchical Risk Parity (`hrp_allocation`), correlation distance, hierarchical seriation, and graph centrality allocation.
  - **`robust`**: Distributionally Robust Mean–Variance optimization (`solve_robust_mean_variance`, `AmbiguitySet`).
  - **`mpc`**: Multi-period Model Predictive Control (`MpcSolver`).
  - **`deep`**: Pure-Rust dense layer & softmax deep portfolio allocator.
  - **`risk_premia`**: Factor covariance & risk premia decomposition.
  - **`greeks`**: Analytical Black–Scholes and Monte Carlo (Pathwise / Likelihood Ratio) Greeks (`bs_greeks`, `aggregate_portfolio_greeks`).

## Usage

```toml
[dependencies]
qallocation = "0.1.3"
```

```rust
use qallocation::{hrp_allocation, types::DMatrix};

let cov = DMatrix::from_row_slice(2, 2, &[0.04, 0.01, 0.01, 0.02]);
let weights = hrp_allocation(&cov);
println!("HRP weights: {:?}", weights);
```

## Testing

```bash
cargo test -p qallocation
```

## License

MIT — Copyright (c) 2026 Ayushman Sarkar.
