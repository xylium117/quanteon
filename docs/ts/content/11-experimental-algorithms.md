# Chapter 11 — Experimental Algorithms & Reference Baselines

Quanteon maintains a strict separation between **verified textbook reference implementations** (`baselines/`) and **research algorithms under evaluation** (`experimental/`) across both the Rust workspace (`quantcore`, `qallocation`, `quanteon-wasm`) and the TypeScript core package (`@quanteon/core`).

An algorithm graduates from `experimental/` only after passing three gates:
1. **Analytical invariant verification:** exact closed-form properties (positivity, convexity, Taylor expansions, fixed points, duality gaps) verified to tight numerical tolerances.
2. **Hostile edge-case testing:** extreme shocks, severe Feller violations, discontinuous payoffs, degenerate initializations, and overflow/underflow regimes.
3. **Reproducible head-to-head benchmarking:** direct comparison against the matching `baselines/` implementation on identical seeds, grids, and hardware—explicitly documenting both where the new method wins *and* where the baseline remains preferable.

```mermaid
flowchart LR
    B["baselines/\nThomas, Heston FT,\nUniform/sinh CN, Duchi"] --> C["Invariant Tests,\nEdge Cases &\nBenchmarks"]
    E["experimental/\nHBPI, SCLHR, GEM-CN,\nmSOE-MLMC, Sig-SDE,\nWDRO, Cheb-TT, Vibrato"] --> C
    C --> W["quanteon-wasm\n(@quanteon/wasm)"]
    C --> UI["Research Lab\n(@quanteon/app)"]
```

---

## 11.1 Hyperbolic-Barrier Positive Integrator (HBPI)

### Motivation and Thinking Process
Consider the Cox–Ingersoll–Ross (CIR) variance stochastic differential equation used in the Heston model:

$$dv_t = \kappa(\theta - v_t)\,dt + \xi\sqrt{v_t}\,dW_t, \qquad \kappa, \theta, \xi > 0, \quad v_0 > 0.$$

By Feller's boundary classification theorem, the origin $v = 0$ is unattainable if and only if $2\kappa\theta \ge \xi^2$. In equity and volatility markets, calibrated parameters routinely violate the Feller condition severely (for example, $\kappa = 0.5, \theta = 0.04, \xi = 1.0 \implies 2\kappa\theta = 0.04 \ll 1.0 = \xi^2$).

A naive explicit Euler–Maruyama step yields $v_{n+1} = v_n + \kappa(\theta - v_n)\Delta t + \xi\sqrt{v_n\Delta t}\,Z_n$. Whenever $Z_n$ is sufficiently negative, $v_{n+1} < 0$, causing $\sqrt{v_{n+1}}$ to produce `NaN`. Standard Full-Truncation Euler (`baselines/heston_ft`) repairs this by clamping $v_n^+ = \max(v_n, 0)$ inside both drift and diffusion, which introduces a systematic upward bias near zero and allows variance paths to stick at $v_n = 0$.

**Design idea.** Instead of clamping after crossing zero, add a *hyperbolic barrier* $-a_n / v$ that tends to $+\infty$ as $v \to 0^+$. Writing the update implicitly in terms of the barrier-augmented variable $\phi_n(v) = v - a_n / v$ forces the solution of the algebraic equation to live strictly in $(0, \infty)$ for *every* finite shock—without using `exp` or `log`.

### Definition (HBPI Single-Step Map)
Given current state $v_n > 0$, step size $\Delta t > 0$, standard normal draw $Z_n \in \mathbb{R}$, and barrier parameter $\gamma > 0$ (default $\gamma = \xi^2 / 4$), define:

$$a_n := \gamma v_n \Delta t > 0, \qquad \Delta M_n := \kappa(\theta - v_n)\Delta t + \xi\sqrt{v_n \Delta t}\,Z_n.$$

The HBPI update defines $v_{n+1}$ as the unique positive root of:

$$v_{n+1} - \frac{a_n}{v_{n+1}} = v_n - \frac{a_n}{v_n} + \Delta M_n. \tag{11.1}$$

Notice that $a_n / v_n = \gamma \Delta t$. Setting $b_n := v_n + \Delta M_n - \gamma\Delta t$ and multiplying both sides of (11.1) by $v_{n+1} > 0$ yields the quadratic equation:

$$v_{n+1}^2 - b_n v_{n+1} - a_n = 0. \tag{11.2}$$

### Lemma 11.1 (Unconditional Existence, Uniqueness, and Strict Positivity)
*For every $v_n > 0$, $\gamma > 0$, $\Delta t > 0$, and every $Z_n \in (-\infty, \infty)$, equation (11.1) admits a unique positive root $v_{n+1} > 0$, given in exact cancellation-free form by:*

$$v_{n+1} = \begin{cases} \dfrac{b_n + d_n}{2} & \text{if } b_n \ge 0, \\[10pt] \dfrac{2 a_n}{d_n - b_n} & \text{if } b_n < 0, \end{cases} \qquad d_n := \sqrt{b_n^2 + 4 a_n}. \tag{11.3}$$

**Proof.** Consider $f(v) = v^2 - b_n v - a_n$. Because $a_n = \gamma v_n \Delta t > 0$, the discriminant satisfies $\Delta = b_n^2 + 4a_n > b_n^2 \ge 0$, so $d_n = \sqrt{\Delta} > |b_n| \ge 0$. The two real roots are $r_\pm = (b_n \pm d_n)/2$. Since $r_+ r_- = -a_n < 0$, the roots have opposite signs: $r_- < 0 < r_+$. Thus $v_{n+1} = r_+$ is the unique positive root.

For floating-point stability, when $b_n < 0$, the direct expression $(b_n + d_n)/2$ subtracts two nearly equal positive numbers when $4a_n \ll b_n^2$, causing catastrophic cancellation. Rationalizing the numerator yields:

$$\frac{b_n + d_n}{2} = \frac{(d_n + b_n)(d_n - b_n)}{2(d_n - b_n)} = \frac{d_n^2 - b_n^2}{2(d_n - b_n)} = \frac{4a_n}{2(d_n - b_n)} = \frac{2a_n}{d_n - b_n}.$$

Because $b_n < 0$, we have $d_n - b_n = d_n + |b_n| > 0$, so both terms in the denominator add constructively with zero cancellation. Computing $d_n = \operatorname{hypot}(b_n, 2\sqrt{a_n})$ further prevents intermediate overflow/underflow in $b_n^2$. $\blacksquare$

### Lemma 11.2 (Exact Fixed Point)
*If $\Delta M_n = 0$, then $v_{n+1} = v_n$ exactly (up to floating-point rounding).*

**Proof.** When $\Delta M_n = 0$, substituting $v_{n+1} = v_n$ into (11.1) gives $v_n - a_n/v_n = v_n - a_n/v_n + 0$. By uniqueness of the positive root (Lemma 11.1), $v_{n+1} = v_n$. $\blacksquare$

### Theorem 11.3 (Local Consistency of Order $O(\Delta t^{3/2})$)
*For fixed $v_n > 0$ and fixed $Z_n \in \mathbb{R}$, as $\Delta t \to 0^+$:*

$$v_{n+1} - v_n = \Delta M_n + O(\Delta t^{3/2}).$$

**Proof.** Rearrange (11.1) as:

$$v_{n+1} - v_n - \Delta M_n = a_n\left(\frac{1}{v_{n+1}} - \frac{1}{v_n}\right) = -a_n \frac{v_{n+1} - v_n}{v_n v_{n+1}}.$$

Substitute $a_n = \gamma v_n \Delta t$ to cancel $v_n$:

$$v_{n+1} - v_n - \Delta M_n = -\gamma \Delta t \frac{v_{n+1} - v_n}{v_{n+1}}. \tag{11.4}$$

Since $\Delta M_n = \xi\sqrt{v_n\Delta t}\,Z_n + O(\Delta t) = O(\Delta t^{1/2})$, it follows that $v_{n+1} = v_n + O(\Delta t^{1/2}) \to v_n > 0$, so $1/v_{n+1} = 1/v_n + O(\Delta t^{1/2})$. Inserting both into the right-hand side of (11.4) gives:

$$v_{n+1} - v_n - \Delta M_n = -\frac{\gamma \xi Z_n}{\sqrt{v_n}}\,\Delta t^{3/2} + O(\Delta t^2) = O(\Delta t^{3/2}).$$

Hence both the $O(\Delta t)$ drift and $O(\Delta t^{1/2})$ diffusion coefficients match Euler–Maruyama exactly, and the single-step discrepancy scales as $\Delta t^{3/2}$. $\blacksquare$

### Complexity and Failure Modes
- **Cost per step:** $O(1)$, using only arithmetic, one `sqrt`, and one `hypot` (zero `exp`/`log`).
- **When to prefer the baseline:** When the Feller condition holds comfortably ($2\kappa\theta \gg \xi^2$) and $\Delta t$ is small, Full-Truncation Euler rarely touches zero and avoids the extra `hypot` per step.

---

## 11.2 Skew-Convex Log-Hyperbolic Risk (SCLHR)

### Motivation and Thinking Process
Classical Markowitz optimization penalizes variance $\frac{1}{2}w^\top \Sigma w$, which treats upside gains and downside losses symmetrically. In fat-tailed crisis regimes, investors care far more about extreme downside losses ($L_t = -w^\top r_t \gg 0$) than upside surprises ($L_t \ll 0$). Conditional Value-at-Risk (CVaR) addresses asymmetry via a piecewise-linear hinge $(L - \alpha)_+$, which is non-smooth at the kink and typically requires an external LP solver.

**Design idea.** Construct a *smooth, globally strictly convex, $C^\infty$ asymmetric loss* $\rho_{\alpha,\beta}(L)$ with parameters $\alpha > \beta > 0$ that behaves like quadratic variance near zero, grows linearly with steeper slope $1/\beta$ on losses, and grows linearly with gentler slope $1/\alpha$ on gains—while possessing a *global Lipschitz constant* so exact-step FISTA with Duchi simplex projection solves it with zero external LP/QP dependencies.

### Definition (SCLHR Objective)
Given return matrix $R \in \mathbb{R}^{T \times n}$ with rows $r_t^\top$, expected return vector $\hat{\mu} \in \mathbb{R}^n$, risk-return trade-off $\lambda \ge 0$, and asymmetry parameters $\alpha > \beta > 0$:

$$\min_{w \in \Delta_n} \; F(w) := \frac{1}{T}\sum_{t=1}^T \rho_{\alpha,\beta}(-w^\top r_t) - \lambda\, w^\top \hat{\mu}, \tag{11.5}$$

$$\rho_{\alpha,\beta}(L) := \frac{1}{\alpha\beta}\ln\!\left(\frac{\beta e^{\alpha L} + \alpha e^{-\beta L}}{\alpha + \beta}\right). \tag{11.6}$$

### Lemma 11.4 (Exact Derivatives and Overflow-Safe Evaluation)
*The first and second derivatives of $\rho_{\alpha,\beta}$ are:*

$$\rho'_{\alpha,\beta}(L) = \frac{e^{\alpha L} - e^{-\beta L}}{\beta e^{\alpha L} + \alpha e^{-\beta L}}, \qquad \rho''_{\alpha,\beta}(L) = \frac{(\alpha + \beta)^2\, e^{(\alpha - \beta)L}}{\bigl(\beta e^{\alpha L} + \alpha e^{-\beta L}\bigr)^2}. \tag{11.7}$$

**Proof.** Differentiating (11.6):

$$\rho'_{\alpha,\beta}(L) = \frac{1}{\alpha\beta}\cdot\frac{\alpha\beta e^{\alpha L} - \alpha\beta e^{-\beta L}}{\beta e^{\alpha L} + \alpha e^{-\beta L}} = \frac{e^{\alpha L} - e^{-\beta L}}{\beta e^{\alpha L} + \alpha e^{-\beta L}}.$$

Differentiating again using the quotient rule:

$$\rho''_{\alpha,\beta}(L) = \frac{(\alpha e^{\alpha L} + \beta e^{-\beta L})(\beta e^{\alpha L} + \alpha e^{-\beta L}) - (e^{\alpha L} - e^{-\beta L})(\alpha\beta e^{\alpha L} - \alpha\beta e^{-\beta L})}{(\beta e^{\alpha L} + \alpha e^{-\beta L})^2}.$$

Expanding the numerator, the $e^{2\alpha L}$ and $e^{-2\beta L}$ terms cancel identically ($\alpha\beta - \alpha\beta = 0$), leaving:

$$\bigl(\alpha^2 + \beta^2 + 2\alpha\beta\bigr) e^{(\alpha - \beta)L} = (\alpha + \beta)^2 e^{(\alpha - \beta)L}.$$

To prevent floating-point overflow for large $|L|$, set $m := \max(\alpha L, -\beta L)$, $u := e^{\alpha L - m} \in (0, 1]$, and $v := e^{-\beta L - m} \in (0, 1]$. Then:

$$\rho_{\alpha,\beta}(L) = \frac{m + \ln(\beta u + \alpha v) - \ln(\alpha + \beta)}{\alpha\beta}, \qquad \rho'_{\alpha,\beta}(L) = \frac{u - v}{\beta u + \alpha v}. \quad \blacksquare$$

### Theorem 11.5 (Strict Convexity, Global Curvature Ceiling, and Asymmetric Limits)
1. **Strict convexity:** $\rho''_{\alpha,\beta}(L) > 0$ for all $L \in \mathbb{R}$, so $F(w)$ is globally convex on $\Delta_n$ (and strictly convex whenever $R$ has full column rank on the tangent space of $\Delta_n$).
2. **Global curvature ceiling:**
   $$M_{\alpha,\beta} := \sup_{L \in \mathbb{R}} \rho''_{\alpha,\beta}(L) = \frac{(\alpha + \beta)^2}{4\alpha\beta},$$
   attained uniquely at $L^* = \frac{1}{\alpha + \beta}\ln(\alpha/\beta)$.
3. **Bounded asymmetric tail gradients:**
   $$\lim_{L \to +\infty} \rho'_{\alpha,\beta}(L) = \frac{1}{\beta} > \frac{1}{\alpha} = -\lim_{L \to -\infty} \rho'_{\alpha,\beta}(L).$$
4. **Local Taylor match:** $\rho_{\alpha,\beta}(L) = \frac{1}{2}L^2 + \frac{\alpha - \beta}{6}L^3 + O(L^4)$.

**Proof.**
1. Immediate from (11.7) since every factor is strictly positive.
2. Let $p := \beta e^{\alpha L} > 0$ and $q := \alpha e^{-\beta L} > 0$. Then $pq = \alpha\beta e^{(\alpha - \beta)L}$, so:
   $$\rho''_{\alpha,\beta}(L) = \frac{(\alpha + \beta)^2}{\alpha\beta}\cdot\frac{pq}{(p + q)^2}.$$
   By the AM–GM inequality, $(p + q)^2 \ge 4pq$, with equality if and only if $p = q \iff \beta e^{\alpha L} = \alpha e^{-\beta L} \iff L = \frac{1}{\alpha + \beta}\ln(\alpha/\beta)$.
3. Dividing numerator and denominator of $\rho'(L)$ by $e^{\alpha L}$ gives $\frac{1 - e^{-(\alpha+\beta)L}}{\beta + \alpha e^{-(\alpha+\beta)L}} \to 1/\beta$ as $L \to +\infty$. Dividing by $e^{-\beta L}$ gives $\frac{e^{(\alpha+\beta)L} - 1}{\beta e^{(\alpha+\beta)L} + \alpha} \to -1/\alpha$ as $L \to -\infty$. Since $\alpha > \beta > 0$, $1/\beta > 1/\alpha$.
4. At $L = 0$: $\rho(0) = 0$, $\rho'(0) = 0$, $\rho''(0) = \frac{(\alpha+\beta)^2}{(\alpha+\beta)^2} = 1$, and differentiating $\rho''$ at $0$ gives $\rho'''(0) = \alpha - \beta$, yielding $\frac{1}{2}L^2 + \frac{\alpha - \beta}{6}L^3 + O(L^4)$. $\blacksquare$

### Solver Architecture & Smoothness Bound
By the chain rule, $\nabla^2 F(w) = \frac{1}{T}\sum_{t=1}^T \rho''(-w^\top r_t)\, r_t r_t^\top \preceq M_{\alpha,\beta}\cdot \frac{1}{T}\sum_{t=1}^T r_t r_t^\top$, yielding the analytical Lipschitz constant:

$$L_{\text{grad}} := \frac{M_{\alpha,\beta}}{T}\sum_{t=1}^T \|r_t\|_2^2.$$

Quanteon minimizes $F(w)$ via FISTA (Nesterov accelerated projected gradient) with exact step size $\eta = 1/L_{\text{grad}}$, O'Donoghue–Candès adaptive gradient restart ($\langle y_k - w_{k+1}, w_{k+1} - w_k \rangle > 0$), and exact $O(n\log n)$ Duchi Euclidean projection onto $\Delta_n$.

- **When to prefer the baseline:** On nearly Gaussian, homoskedastic returns, Ledoit–Wolf minimum-variance avoids the slight efficiency trade-off of asymmetric tail penalization.

---

## 11.3 Gamma-Equidistributed Moving-Mesh Crank–Nicolson (GEM-CN)

### Motivation and Thinking Process
For American puts (moving free boundary $S^*(\tau)$) and discrete-dividend barrier options, the second derivative $\Gamma = \partial^2 V / \partial S^2$ is sharply localized and moves with time-to-maturity $\tau = T - t$. Uniform grids waste nodes in flat regions; static `sinh`-stretched grids cluster nodes only at a single pre-chosen strike.

### Moving-Frame PDE
Transforming Black–Scholes onto computational coordinate $\xi \in [0, 1]$ with moving nodes $S(\xi, \tau)$ introduces the grid-velocity advection term $\dot{S} V_S$:

$$\frac{\partial V}{\partial \tau} - \dot{S}(\xi,\tau)\frac{\partial V}{\partial S} = \frac{1}{2}\sigma^2 S^2 \frac{\partial^2 V}{\partial S^2} + r S \frac{\partial V}{\partial S} - r V. \tag{11.8}$$

### Dollar-Gamma Monitor & Monotone Equidistribution
Define the regularized dollar-Gamma monitor:

$$M_i^k := \sqrt{1 + \eta \bigl(S_i^2 V_{SS,i}^k\bigr)^2} \ge 1,$$

followed by spatial smoothing passes $M_i \leftarrow \frac{1}{4}M_{i-1} + \frac{1}{2}M_i + \frac{1}{4}M_{i+1}$. The updated mesh $S^{k+1}$ solves the 1D discrete equidistribution system:

$$M_{i+1/2}^k\bigl(S_{i+1}^{k+1} - S_i^{k+1}\bigr) - M_{i-1/2}^k\bigl(S_i^{k+1} - S_{i-1}^{k+1}\bigr) = 0, \qquad i = 1, \dots, N-1, \tag{11.9}$$

with fixed endpoints $S_0^{k+1} = 0$ and $S_N^{k+1} = S_{\max}$, where $M_{i\pm 1/2}^k = \frac{1}{2}(M_i^k + M_{i\pm 1}^k) > 0$.

### Lemma 11.6 (Strict Node Monotonicity & $O(N)$ Solvability)
*The tridiagonal matrix in (11.9) is strictly diagonally dominant at the boundary rows and irreducibly diagonally dominant at all interior rows, so the Thomas algorithm produces a unique solution satisfying $S_0^{k+1} < S_1^{k+1} < \dots < S_N^{k+1}$ in strictly $O(N)$ operations.*

**Proof.** Rewrite (11.9) as $M_{i+1/2}^k(S_{i+1}^{k+1} - S_i^{k+1}) = M_{i-1/2}^k(S_i^{k+1} - S_{i-1}^{k+1}) = C$ for some constant $C$. Summing $\Delta S_i = C / M_{i+1/2}^k$ from $i = 0$ to $N-1$ gives:

$$S_{\max} - 0 = C \sum_{i=0}^{N-1} \frac{1}{M_{i+1/2}^k} \implies C = \frac{S_{\max}}{\sum_{i=0}^{N-1} (M_{i+1/2}^k)^{-1}} > 0.$$

Therefore every increment satisfies $S_{i+1}^{k+1} - S_i^{k+1} = C / M_{i+1/2}^k > 0$. Convex relaxation $S_i \leftarrow (1 - \omega)S_i^k + \omega S_i^{k+1}$ ($\omega \in (0, 1]$) preserves strict monotonicity since convex combinations of strictly increasing sequences are strictly increasing. $\blacksquare$

### Implicit Upwind Stabilization
In the PDE step, physical diffusion and drift use Crank–Nicolson ($\theta = 0.5$ after 2 Rannacher backward-Euler steps). The mesh-velocity advection term $\dot{S} V_S$ is treated **fully implicitly** ($\theta_{\text{mesh}} = 1.0$) with Péclet-adaptive upwind switching whenever $\text{Pe}_i = |rS_i + \dot{S}_i|\frac{h_- + h_+}{2 D_i} > 1$, preventing CFL blow-up near payoff kinks.

- **When to prefer the baseline:** For plain European options with a fixed strike and no dividend jumps, a static `sinh` grid avoids the per-step equidistribution solve.

---

## 11.4 Adaptive mSOE + Dual-Hierarchy MLMC (`msoe_mlmc` / `msoeMlmc.ts`)

The rough Bergomi model drives instantaneous variance with a singular Volterra kernel $K(t) = t^{H - 1/2}$ ($H \in (0, 0.5)$). Direct Cholesky sampling requires $O(N^3)$ setup and $O(N^2)$ simulation per path. Using the Laplace integral identity for $\alpha = \frac{1}{2} - H \in (0, \frac{1}{2})$:

$$t^{-\alpha} = \frac{1}{\Gamma(\alpha)} \int_0^\infty x^{\alpha - 1} e^{-xt}\,dx = \frac{1}{\Gamma(\alpha)} \int_{-\infty}^\infty x^\alpha e^{-xt}\,du \qquad (x = e^u, \; dx = x\,du),$$

trapezoidal quadrature on a log-spaced grid produces a Modified Sum-of-Exponentials (mSOE) Markovian lift $K(t) \approx \sum_{m=1}^M w_m e^{-x_m t}$, reducing per-path cost from $O(N^3)$ to $O(M \cdot N)$.

**Dual-hierarchy coupling.** Level $\ell$ refines both time step $\Delta t_\ell = \Delta t_0 / r^\ell$ and kernel rank $M_\ell = M_0 + \ell$. Fine and coarse paths share the *exact same* underlying Brownian increments via summation $\Delta W_k^{\text{coarse}} = \sum_{j=0}^{r-1} \Delta W_{rk+j}^{\text{fine}}$, maximizing cross-level correlation so the MLMC telescoping estimator:

$$\hat{Y} = \mathbb{E}_N[P_0] + \sum_{\ell=1}^L \mathbb{E}_{N_\ell}[P_\ell - P_{\ell-1}]$$

achieves target RMSE $\epsilon$ with drastically reduced total work.

---

## 11.5 Offline–Online Sparse Signature SDEs (`sig_sde` / `sigSde.ts`)

By Chen's identity, the truncated level-2 signature of a path $X$ over $[0, T]$ is updated multiplicatively via $S(X)_{0, t_{k+1}} = S(X)_{0, t_k} \otimes \exp(\Delta X_k)$. For any signature-linear payoff functional $f(X) = \langle \ell, S(X)_{0, T} \rangle$, linearity of expectation gives:

$$\mathbb{E}[f(X)] = \bigl\langle \ell, \mathbb{E}[S(X)_{0, T}] \bigr\rangle.$$

Quanteon splits calibration into two phases:
1. **Offline:** Precompute the feature matrix $\Phi$ of truncated level-2 signatures once and apply $L_1$-magnitude pruning to retain only the most informative coordinates.
2. **Online:** Calibrate $\ell$ to target option prices by solving the ridge-regularized normal equations $(\Phi^\top \Phi + \lambda I)\ell = \Phi^\top y$ via Cholesky factorization—**zero path re-simulation inside the optimizer loop**.

---

## 11.6 Certified Wasserstein DRO (`wasserstein_dro` / `wassersteinDro.ts`)

Given empirical returns $r_1, \dots, r_T \in \mathbb{R}^n$ and capped long-only simplex $\mathcal{W} = \{w \in \mathbb{R}^n : 0 \le w_i \le u, \; \sum_i w_i = 1\}$, order-1 Wasserstein distributionally robust optimization with $L_2$ regularization solves:

$$\min_{w \in \mathcal{W}} \; c^\top w + \delta_t \|w\|_\infty + \frac{\gamma}{2}\|w\|_2^2, \qquad c := -\frac{1}{T}\sum_{t=1}^T r_t,$$

where the adaptive ambiguity radius $\delta_t = s \cdot \hat{\sigma}_t / \sqrt{T}$ scales with cross-sectional dispersion. Introducing dual variable $y \in \mathbb{R}^n$ with $\|y\|_1 \le \delta_t$ yields the saddle-point problem solved by warm-started Chambolle–Pock PDHG splitting. At termination, Quanteon evaluates both the primal objective $P(w)$ and dual lower bound $D(y)$, returning the **exact optimality-gap certificate** $P(w) - D(y) \ge 0$.

---

## 11.7 Chebyshev-Lobatto + Implicit PDE Defect Correction (`cheb_tt_pde` / `chebTtPde.ts`)

For a 3D basket option on $[0, S_{\max}]^3$, Quanteon discretizes the backward-Euler step on Chebyshev–Lobatto nodes $x_j = \frac{1}{2}S_{\max}(1 - \cos(\pi j / (m-1)))$ to resolve boundary and payoff curvature accurately. Starting from a low-cost predictor $V^{(0)}$, damped Jacobi defect-correction sweeps solve:

$$V^{(k+1)} = V^{(k)} + \omega D^{-1}\bigl(b - A V^{(k)}\bigr),$$

reporting both `initialResidualLinf` ($\|b - A V^{(0)}\|_\infty$) and `finalResidualLinf` ($\|b - A V^{(k)}\|_\infty$) as a deterministic computable error certificate. *Limitation:* on full tensor grids, cost scales as $O(m^d)$; beyond $d = 3$, compressed tensor-train core contractions are required.

---

## 11.8 Hybrid AAD–Vibrato Greeks (`aad_vibrato` / `aadVibrato.ts`)

Pathwise reverse-mode Adjoint Algorithmic Differentiation (AAD) computes all $P$ sensitivities in $O(1)$ adjoint sweeps—*provided the payoff is almost everywhere differentiable*. For digital or barrier options with jump discontinuities (e.g., $\mathbf{1}_{S_T > K}$), the pathwise derivative is a Dirac delta ($\delta(S_T - K)$), which evaluates to zero almost everywhere and produces completely wrong Greeks.

**Graph-partitioned hybrid estimator.** Run reverse-mode AAD through the smooth SDE propagation steps $[0, t_{N-1}]$, then switch to the conditional Gaussian Likelihood-Ratio (Vibrato) estimator across the terminal transition $[t_{N-1}, T]$:

$$\Delta_{\text{vib}} = \mathbb{E}\!\left[ e^{-rT} \Phi(S_T) \cdot \frac{\partial \ln p(S_T \mid S_{N-1})}{\partial S_{N-1}} \cdot \frac{\partial S_{N-1}}{\partial S_0} \right].$$

With antithetic pairing on the terminal Gaussian draw, this yields unbiased Delta and Vega without hand-smoothed payoff approximations, while preserving $O(1)$ scaling in parameter count $P$.
