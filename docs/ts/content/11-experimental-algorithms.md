# Chapter 11 — Experimental Algorithms & Reference Baselines (`@quanteon/core/experimental`)

Quanteon separates verified textbook implementations (`baselines/`) from research algorithms under evaluation (`experimental/`) across both the Rust workspace (`quantcore`, `qallocation`, `quanteon-wasm`) and the TypeScript core package (`@quanteon/core`).

An algorithm moves out of `experimental/` only after it satisfies analytical invariant checks, edge-case tests, and direct comparisons against its baseline.

```mermaid
flowchart LR
    B["baselines/\nThomas, Heston FT,\nUniform/sinh CN, Duchi"] --> C["Shared Tests &\nParity Checks"]
    E["experimental/\nHBPI, SCLHR, GEM-CN,\nmSOE-MLMC, Sig-SDE,\nWDRO, Cheb-TT, Vibrato"] --> C
    C --> W["quanteon-wasm\n(@quanteon/wasm)"]
    C --> UI["Research Lab\n(@quanteon/app)"]
```

---

## 1. Hyperbolic-Barrier Positive Integrator (HBPI)

For the CIR/Heston variance process $dv_t = \kappa(\theta - v_t)\,dt + \xi\sqrt{v_t}\,dW_t$, standard Full-Truncation Euler (`baselines/heston_ft`) allows intermediate variance values to cross zero and clamps them inside the drift and diffusion terms.

HBPI replaces the explicit update with the implicit single-step map:

$$v_{n+1} - \frac{a_n}{v_{n+1}} = v_n - \frac{a_n}{v_n} + \Delta M_n, \qquad a_n = \gamma v_n \Delta t, \quad \Delta M_n = \kappa(\theta - v_n)\Delta t + \xi\sqrt{v_n\Delta t}\,Z_n$$

With $b_n = v_n + \Delta M_n - \gamma\Delta t$ and overflow-safe hypotenuse $d_n = \operatorname{hypot}(b_n, 2\sqrt{\gamma v_n \Delta t})$, the positive root is evaluated without catastrophic cancellation and without `exp`/`log`:

$$v_{n+1} = \begin{cases} \dfrac{b_n + d_n}{2} & b_n \ge 0 \\[8pt] \dfrac{2\gamma v_n \Delta t}{d_n - b_n} & b_n < 0 \end{cases}$$

- **Verified properties:** strict positivity ($v_{n+1} > 0$) across extreme shocks, exact fixed point when $\Delta M_n = 0$, and $O(\Delta t^{3/2})$ single-step discrepancy relative to Euler–Maruyama.
- **When to prefer baseline:** when the Feller condition holds comfortably ($2\kappa\theta \gg \xi^2$) and $\Delta t$ is small, Full-Truncation Euler avoids the extra `hypot`/`sqrt` per step.

---

## 2. Skew-Convex Log-Hyperbolic Risk (SCLHR)

SCLHR minimizes a smooth asymmetric loss over the probability simplex $\Delta_n = \{w \ge 0,\; \sum_i w_i = 1\}$:

$$\min_{w \in \Delta_n} \; F(w) = \frac{1}{T}\sum_{t=1}^T \rho_{\alpha,\beta}(-w^\top r_t) - \lambda\, w^\top \hat{\mu}, \qquad \rho_{\alpha,\beta}(L) = \frac{1}{\alpha\beta}\ln\!\left(\frac{\beta e^{\alpha L} + \alpha e^{-\beta L}}{\alpha + \beta}\right)$$

with $\alpha > \beta > 0$. Both $\rho_{\alpha,\beta}$ and its derivative use a log-sum-exp shift $m = \max(\alpha L, -\beta L)$ to prevent overflow. The global curvature ceiling is $M_{\alpha,\beta} = \frac{(\alpha+\beta)^2}{4\alpha\beta}$, enabling exact-step FISTA with adaptive gradient restart and $O(n\log n)$ Duchi Euclidean simplex projection.

- **Verified properties:** local Taylor expansion $\frac{1}{2}L^2 + \frac{\alpha-\beta}{6}L^3 + O(L^4)$, asymmetric gradient limits $1/\beta > 1/\alpha$, and unique convergence from random simplex initializations.
- **When to prefer baseline:** on near-Gaussian, homoskedastic returns, Ledoit–Wolf minimum-variance avoids the small efficiency loss from asymmetric tail penalization.

---

## 3. Gamma-Equidistributed Moving-Mesh Crank-Nicolson (GEM-CN)

Transforming 1D Black–Scholes onto moving nodes $S(\xi,\tau)$ ($\tau = T - t$) gives:

$$\frac{\partial V}{\partial \tau} - \dot{S}(\xi,\tau)\frac{\partial V}{\partial S} = \frac{1}{2}\sigma^2 S^2 \frac{\partial^2 V}{\partial S^2} + r S \frac{\partial V}{\partial S} - r V$$

At each step after Rannacher smoothing, a smoothed dollar-Gamma monitor $M_i^k = \sqrt{1 + \eta (S_i^2 V_{SS,i}^k)^2}$ drives a strictly diagonally dominant $O(N)$ tridiagonal equidistribution solve via the Thomas algorithm, preserving strict node monotonicity $S_0 < S_1 < \dots < S_N$. The mesh-velocity advection term $\dot{S} V_S$ is treated implicitly with Péclet-adaptive upwind stabilization so abrupt grid motion around payoff kinks cannot trigger CFL instability.

- **When to prefer baseline:** for plain European options with a fixed strike and no dividend jump, a static `sinh` grid avoids the per-step mesh solve overhead.

---

## 4. Adaptive mSOE + Dual-Hierarchy MLMC (`msoe_mlmc` / `msoeMlmc.ts`)

Approximates the rough Bergomi kernel $t^{H - 1/2}$ ($H \in (0, 0.5)$) via a geometric Laplace-quadrature sum of exponentials, reducing per-path cost from $O(N^3)$ (Cholesky) to $O(M \cdot N)$. Dual-hierarchy MLMC couples coarse and fine levels by exact summation of fine Brownian increments while refining both time steps and kernel rank $M_\ell$.

---

## 5. Offline–Online Sparse Signature SDEs (`sig_sde` / `sigSde.ts`)

Precomputes truncated level-2 Chen path signatures offline, applies L1-magnitude sparsity pruning to drop uninformative coordinates, and performs online ridge-regularized Cholesky calibration with zero path re-simulation inside the calibration loop.

---

## 6. Certified Wasserstein DRO (`wasserstein_dro` / `wassersteinDro.ts`)

Solves order-1 Wasserstein Distributionally Robust Optimization over the capped long-only simplex with dispersion-adaptive ambiguity radius $\delta_t$ via warm-started Chambolle–Pock PDHG splitting, returning an explicit primal–dual optimality-gap certificate $P(w) - D(y) \ge 0$.

---

## 7. Chebyshev-Lobatto + Implicit PDE Defect Correction (`cheb_tt_pde` / `chebTtPde.ts`)

Initializes a 3D basket backward-Euler problem on Chebyshev-Lobatto nodes and applies damped Jacobi defect-correction sweeps, outputting both `initialResidualLinf` and `finalResidualLinf`. Beyond three dimensions, full tensor-grid residual evaluation scales as $O(m^d)$ and requires tensor-train core contractions.

---

## 8. Hybrid AAD–Vibrato Greeks (`aad_vibrato` / `aadVibrato.ts`)

Runs reverse-mode AAD through smooth propagation steps $[0, t_{N-1}]$ and switches automatically to an antithetic conditional Gaussian likelihood-ratio estimator on the terminal transition $[t_{N-1}, T]$, producing unbiased Delta and Vega for discontinuous payoffs (e.g., digital options) without hand-smoothed payoff hacks.
