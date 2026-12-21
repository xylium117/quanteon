# Experimental Algorithms & Reference Baselines

Quanteon keeps classical textbook implementations under `baselines/` and research algorithms under `experimental/` in both the Rust crates (`quantcore`, `qallocation`) and the TypeScript core package (`@quanteon/core`).

An algorithm moves out of `experimental/` only after it passes analytical invariant checks, edge-case tests, and direct comparisons against its baseline.

---

## Layout

| Domain | Baseline (`baselines/`) | Experimental (`experimental/`) |
| :--- | :--- | :--- |
| Variance SDEs | Full-Truncation Euler (`heston_ft`) | Hyperbolic-Barrier Positive Integrator (`hbpi`) |
| 1D PDE Pricing | Thomas TDMA, uniform & `sinh` Crank-Nicolson (`thomas`, `crank_nicolson`) | Gamma-Equidistributed Moving-Mesh Crank-Nicolson (`gem_cn`) |
| Portfolio Risk | Markowitz, Ledoit–Wolf, HRP, Duchi simplex projection | Skew-Convex Log-Hyperbolic Risk (`sclhr`) |
| Rough Volatility | Cholesky fBm (`sample_fbm_cholesky`) | Adaptive mSOE + Dual-Hierarchy MLMC (`msoe_mlmc`) |
| Calibration | Standard Monte Carlo re-simulation | Offline–Online Sparse Signature SDEs (`sig_sde`) |
| Robust Allocation | Sample / Ledoit–Wolf mean-variance | Certified Wasserstein DRO with PDHG (`wasserstein_dro`) |
| High-Dim PDEs | Static finite differences / Monte Carlo | Chebyshev-Lobatto + Defect Correction (`cheb_tt_pde`) |
| Discontinuous Greeks | Finite differences / basic LR | Hybrid AAD–Vibrato (`aad_vibrato`) |

---

## Algorithms

### Hyperbolic-Barrier Positive Integrator (Shadow-HBPI)
- **Files:** `quantcore/src/experimental/hbpi.rs`, `packages/core/src/experimental/index.ts`
- **Idea:** Latent signed variance `v_raw` (Full-Truncation drift/diffusion) paired with the cancellation-free HBPI `hypot` projection ($a_n = \gamma v_n (\Delta t)^2$, zero `exp`/`log` calls) to strictly positive observed variance `v_pos > 0` and an $\mathcal{F}_{t_n}$-adapted spot update.
- **Properties:** Strictly positive ($v_{\text{pos}} > 0$) for any finite shock, exact fixed point when $\Delta M_n = 0$, $O(\Delta t^{5/2})$ local accuracy, and matches Full-Truncation Euler & Fourier Heston in both Feller-satisfied (`10.290`/`10.372` vs. `10.394`) and Feller-violated (`8.534`/`8.684` vs. `8.325`) regimes.

### Skew-Convex Log-Hyperbolic Risk (SCLHR)
- **Files:** `qallocation/src/experimental/sclhr.rs`, `packages/core/src/experimental/index.ts`
- **Idea:** Smooth asymmetric loss $\rho_{\alpha,\beta}(L) = \frac{1}{\alpha\beta}\ln\!\bigl(\frac{\beta e^{\alpha L} + \alpha e^{-\beta L}}{\alpha + \beta}\bigr)$ ($\alpha > \beta > 0$) minimized over the simplex via FISTA with adaptive gradient restart and exact $O(n\log n)$ Duchi projection.
- **Properties:** Evaluated with log-sum-exp shifting; exact curvature ceiling $M_{\alpha,\beta} = \frac{(\alpha+\beta)^2}{4\alpha\beta}$; unique global optimum from any simplex initialization.
- **When to prefer baseline:** On genuinely Gaussian, homoskedastic returns, symmetric variance estimators like Ledoit–Wolf avoid the small efficiency loss of asymmetric tail penalization.

### Gamma-Equidistributed Moving-Mesh Crank-Nicolson (GEM-CN)
- **Files:** `quantcore/src/experimental/gem_cn.rs`, `packages/core/src/experimental/index.ts`
- **Idea:** Adapts spatial grid nodes using a smoothed dollar-Gamma monitor via an $O(N)$ tridiagonal M-matrix solve (guaranteeing $S_0 < S_1 < \dots < S_N$), paired with an implicit upwind-stabilized mesh-advection term in the moving-frame Crank-Nicolson step.
- **When to prefer baseline:** For plain European options without a moving free boundary or discrete dividend jump, a static `sinh` grid avoids the per-step mesh solve overhead.

### Adaptive mSOE + Dual-Hierarchy MLMC
- **Files:** `quantcore/src/experimental/msoe_mlmc.rs`, `packages/core/src/experimental/msoeMlmc.ts`
- **Idea:** Approximates the rough Bergomi kernel $t^{H-1/2}$ with a geometric Laplace-quadrature sum of exponentials (`O(M * N)` per path) and couples coarse/fine levels by exact increment summation while refining both time steps and kernel rank.
- **When to prefer baseline:** At very small step counts ($N \le 32$), direct Cholesky factorization avoids multi-level pilot overhead.

### Offline–Online Sparse Signature SDEs
- **Files:** `quantcore/src/experimental/sig_sde.rs`, `packages/core/src/experimental/sigSde.ts`
- **Idea:** Precomputes truncated level-2 Chen path signatures offline, prunes low-magnitude coordinates by L1 threshold, and fits linear coefficients online via Cholesky ridge regression with zero path re-simulation.
- **When to prefer baseline:** Narrow barriers or highly discontinuous payoffs may require higher truncation depth than level 2.

### Certified Wasserstein DRO
- **Files:** `qallocation/src/experimental/wasserstein_dro.rs`, `packages/core/src/experimental/wassersteinDro.ts`
- **Idea:** Solves order-1 Wasserstein DRO over the capped long-only simplex with dispersion-adaptive ambiguity radius $\delta_t$ using warm-started Chambolle–Pock PDHG, outputting a computable primal–dual gap $P(w) - D(y) \ge 0$.
- **When to prefer baseline:** When regularization $\gamma \to 0$ on small universes, interior-point QP solvers converge in fewer iterations.

### Chebyshev-Lobatto + Implicit PDE Defect Correction
- **Files:** `quantcore/src/experimental/cheb_tt_pde.rs`, `packages/core/src/experimental/chebTtPde.ts`
- **Idea:** Computes a 3D basket backward-Euler predictor on Chebyshev-Lobatto nodes and applies damped Jacobi defect-correction sweeps, returning both `initial_residual_linf` and `final_residual_linf`.
- **When to prefer baseline:** Beyond 3 dimensions, full tensor-grid residual evaluation grows as $O(m^d)$ and requires full tensor-train core contractions.

### Hybrid AAD–Vibrato Greeks
- **Files:** `quantcore/src/experimental/aad_vibrato.rs`, `packages/core/src/experimental/aadVibrato.ts`
- **Idea:** Propagates sensitivities through smooth steps $[0, t_{N-1}]$ using reverse-mode AAD and switches to an antithetic conditional Gaussian likelihood-ratio estimator on the terminal step for discontinuous payoffs.
- **When to prefer baseline:** When closed-form analytical Greeks exist, or when $\sigma\sqrt{\Delta t}$ is extremely small, analytical formulas avoid the $1/\sigma$ score variance.
