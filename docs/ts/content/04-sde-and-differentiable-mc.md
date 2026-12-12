# Chapter 4 — Exact SDE Simulation, Differentiable Monte Carlo & Adjoint AD

This chapter details the stochastic calculus, zero-bias exact transition samplers, Broadie–Kaya affine jump-diffusion simulation, and automatic sensitivity (Greeks) computation implemented in `packages/core/src/engine/`.

---

## 1. Itô Stochastic Calculus & Discretization Theory

Let $(\Omega, \mathcal{F}, \{\mathcal{F}_t\}_{t \ge 0}, \mathbb{P})$ be a filtered probability space supporting a standard Brownian motion $W_t$. An Itô diffusion satisfies:

$$dX_t = a(t, X_t)\,dt + b(t, X_t)\,dW_t$$

assuming Lipschitz continuity and linear growth conditions on drift $a$ and diffusion $b$ to guarantee a unique strong solution (Karatzas & Shreve, 1991).

**Theorem 4.1 (Itô's Lemma).** *If $g(t, x) \in C^{1, 2}([0, T] \times \mathbb{R})$, then $Y_t = g(t, X_t)$ is an Itô process satisfying (using $(dW_t)^2 = dt$):*

$$dg(t, X_t) = \left(\frac{\partial g}{\partial t} + a(t, X_t)\frac{\partial g}{\partial x} + \frac{1}{2}b(t, X_t)^2 \frac{\partial^2 g}{\partial x^2}\right)dt + b(t, X_t)\frac{\partial g}{\partial x}\,dW_t$$

Applying Theorem 4.1 to Geometric Brownian Motion $dS_t = \mu S_t\,dt + \sigma S_t\,dW_t$ via $g(S) = \ln S$ yields the exact log-return transition without discretization bias.

---

## 2. Exact Transition Samplers (`exactSampling.ts`, `broadieKaya.ts`)

### 2.1 Exact Geometric Brownian Motion (GBM)

Integrating $d(\ln S_t) = (\mu - \frac{1}{2}\sigma^2)dt + \sigma\,dW_t$ from $t$ to $t + \Delta t$:

$$S_{t + \Delta t} = S_t \exp\!\left(\left(\mu - \frac{1}{2}\sigma^2\right)\Delta t + \sigma\sqrt{\Delta t}\, Z\right), \qquad Z \sim \mathcal{N}(0, 1)$$

This transition is exact for any step size $\Delta t > 0$ and preserves positivity $S_t > 0$ almost surely.

### 2.2 Exact Cox–Ingersoll–Ross (CIR) Process (`sampleNonCentralChiSquared`)

The square-root variance diffusion $dv_t = \kappa(\theta - v_t)\,dt + \xi\sqrt{v_t}\,dW_t$ satisfies the Feller boundary condition $2\kappa\theta \ge \xi^2$ for strict positivity $v_t > 0$. Feller (1951) and Cox, Ingersoll, and Ross (1985) established that $v_T \mid v_s$ follows a scaled non-central chi-squared distribution:

$$v_T = c(s, T) \cdot \chi^2_d(\lambda), \qquad c(s, T) = \frac{\xi^2(1 - e^{-\kappa(T-s)})}{4\kappa}, \quad d = \frac{4\kappa\theta}{\xi^2}, \quad \lambda = \frac{4\kappa e^{-\kappa(T-s)}}{\xi^2(1 - e^{-\kappa(T-s)})}\,v_s$$

Quanteon samples $\chi^2_d(\lambda)$ exactly as a Poisson mixture of central chi-squares ($\chi^2_{d + 2K}$ with $K \sim \operatorname{Poisson}(\lambda/2)$) when $d > 1$, or via standard Gamma/Gaussian decomposition for small $d$.

### 2.3 Broadie–Kaya Exact Heston Simulation (`broadieKaya.ts`)

```mermaid
flowchart LR
    VS["Initial Variance v_s"] --> VT["Step 1: Exact CIR Sample\nv_T ~ c · chi2_d(lambda)"]
    VS & VT --> IV["Step 2: Fourier Characteristic Inversion\nSample int_s^T v_u du | (v_s, v_T) via Bessel I_nu"]
    VS & VT & IV --> WT["Step 3: Recover Correlated Integral\nint sqrt(v_u) dW2_u = (v_T - v_s - kappa theta Delta + kappa intV)/xi"]
    WT & IV --> ST["Step 4: Exact Conditional Log-Price\nln S_T ~ N(mu_cond, (1 - rho^2) intV)"]
```

For the correlated Heston stochastic volatility system ($dW_{1,t} dW_{2,t} = \rho\,dt$), Broadie and Kaya (2006) avoid Euler–Maruyama negative-variance bias by sampling $(v_T, \int_0^T v_s\,ds, \ln S_T)$ jointly:

1. Sample $v_T \mid v_0$ exactly via non-central $\chi^2_d(\lambda)$.
2. Given $(v_0, v_T)$, invert the exact conditional characteristic function of the integrated variance $V = \int_0^T v_s\,ds$:
   $$\Phi(a) = \frac{\gamma(a)e^{-\frac{1}{2}(\gamma(a)-\kappa)T}(1 - e^{-\kappa T})}{\kappa(1 - e^{-\gamma(a)T})} \exp\!\left(\frac{v_0 + v_T}{\xi^2}\left[\frac{\kappa(1+e^{-\kappa T})}{1-e^{-\kappa T}} - \frac{\gamma(a)(1+e^{-\gamma(a)T})}{1-e^{-\gamma(a)T}}\right]\right) \frac{I_{0.5d-1}\!\left(\sqrt{v_0 v_T}\frac{4\gamma(a)e^{-\gamma(a)T/2}}{\xi^2(1-e^{-\gamma(a)T})}\right)}{I_{0.5d-1}\!\left(\sqrt{v_0 v_T}\frac{4\kappa e^{-\kappa T/2}}{\xi^2(1-e^{-\kappa T})}\right)}$$
   where $\gamma(a) = \sqrt{\kappa^2 - 2\xi^2 i a}$ and $I_\nu$ is the modified Bessel function of the first kind (`besselI`). Numerical CDF inversion uses Fourier cosine/trapezoidal quadrature followed by inverse interpolation.
3. Recover $\int_0^T \sqrt{v_s}\,dW_{2,s} = \frac{1}{\xi}(v_T - v_0 - \kappa\theta T + \kappa V)$ and sample $\ln S_T \mid (v_0, v_T, V)$ from a conditional Normal distribution with variance $(1 - \rho^2)V$.

---

## 3. Differentiable Monte Carlo & Greeks (`differentiableMC.ts`, `greeks.ts`)

Computing sensitivity derivatives $\frac{\partial}{\partial \theta} \mathbb{E}[e^{-rT} f(S_T(\theta))]$ via naive finite differences $\frac{V(\theta + h) - V(\theta - h)}{2h}$ suffers from $\mathcal{O}(p)$ resimulations and severe Monte Carlo variance blow-up when payoffs are discontinuous ($\operatorname{Var} \propto h^{-1}$ or $h^{-2}$). Quanteon implements all three variance-efficient derivative estimators verified against `verifyGreeksFD`:

### 3.1 Pathwise Derivative Method (Infinitesimal Perturbation Analysis)

**Theorem 4.2 (Pathwise Differentiation).** *If $f$ is Lipschitz continuous and differentiable almost everywhere, and $S_T(\theta)$ is pathwise differentiable with bounded derivative uniformly integrable in expectation, differentiation commutes with expectation:*

$$\frac{\partial}{\partial \theta}\mathbb{E}[e^{-rT} f(S_T(\theta))] = \mathbb{E}\!\left[\frac{\partial}{\partial \theta}\big(e^{-rT} f(S_T(\theta))\big)\right]$$

For a European call $f(S_T) = (S_T - K)^+$ under GBM, the chain rule gives low-variance first-order Greeks (Broadie & Glasserman, 1996):

$$\Delta_{\text{PW}} = \mathbb{E}\!\left[e^{-rT} \mathbf{1}_{\{S_T > K\}} \frac{S_T}{S_0}\right], \qquad \nu_{\text{PW}} = \mathbb{E}\!\left[e^{-rT} \mathbf{1}_{\{S_T > K\}} S_T \big(-\sigma T + \sqrt{T} Z\big)\right]$$

*Limitation*: Because $\mathbf{1}_{\{S_T > K\}}$ has distributional Dirac-delta derivative at $S_T = K$, second-order Gamma ($\Gamma$) and digital payoffs violate Lipschitz continuity and cannot be computed via pure pathwise differentiation.

### 3.2 Likelihood Ratio / Score Function Method (`differentiableMC.ts`)

Instead of differentiating $f(S_T(\theta))$, differentiate the transition probability density $p_\theta(x)$ (Glynn, 1990):

$$\frac{\partial}{\partial \theta}\mathbb{E}[e^{-rT} f(X)] = \int e^{-rT} f(x) \frac{\partial p_\theta(x)}{\partial \theta}\,dx = \mathbb{E}\!\left[e^{-rT} f(X)\,\frac{\partial \ln p_\theta(X)}{\partial \theta}\right]$$

The score function $S_\theta(X) = \nabla_\theta \ln p_\theta(X)$ requires **zero differentiability of the payoff $f$**—valid for digital options, barriers, and Gamma ($\Gamma$ via second-order score):

$$\Gamma_{\text{LR}} = \mathbb{E}\!\left[e^{-rT} f(S_T)\, \frac{Z^2 - 1 - Z\sigma\sqrt{T}}{S_0^2 \sigma^2 T}\right], \qquad \Delta_{\text{LR}} = \mathbb{E}\!\left[e^{-rT} f(S_T)\, \frac{Z}{S_0 \sigma \sqrt{T}}\right]$$

*Hybrid Estimators (`greeks.ts`)*: Combine pathwise $\Delta, \nu$ (lowest variance) with likelihood-ratio or smooth-proxy $\Gamma, \text{Vanna}, \text{Volga}$.

---

## 4. Reverse-Mode Adjoint Algorithmic Differentiation (`adjointAD.ts`)

When pricing portfolios or multi-asset books depending on $p \gg 1$ parameters (correlations, local volatilities, discount factors), finite differences and forward-mode AD scale as $\mathcal{O}(p)$. Reverse-mode **Adjoint Algorithmic Differentiation (AAD)** computes **all $p$ sensitivities simultaneously in $\mathcal{O}(1)$ cost relative to $p$**.

```mermaid
flowchart LR
    IN["Inputs x_1..x_p\nTape Nodes (val, adj=0)"] --> FWD["Forward Pass\nEvaluate Graph & Record Binary/Unary Ops on Tape"]
    FWD --> OUT["Scalar Payoff y\nSeed y.adj = 1.0"]
    OUT --> BWD["Reverse Adjoint Sweep (top-to-bottom)\nAccumulate adj_i += (d op / d x_i) * adj_out"]
    BWD --> GR["Full Gradient Vector\n(dy/dx_1, ..., dy/dx_p) in 1 Sweep"]
```

Let a scalar computation decompose into elementary operations $v_k = \varphi_k(u_{k,1}, \dots, u_{k,m})$ for $k = 1, \dots, M$, terminating at $y = v_M$. Define the **adjoint** of node $v_k$ as $\bar{v}_k = \frac{\partial y}{\partial v_k}$. By the multivariable chain rule:

$$\bar{v}_i = \sum_{k : v_i \in \operatorname{parents}^{-1}(v_k)} \bar{v}_k \frac{\partial \varphi_k}{\partial v_i}$$

**Theorem 4.3 (Baur–Strassen Computational Complexity Bound).** *For any scalar arithmetic program taking $T_{\text{eval}}$ operations over $p$ inputs, reverse-mode AAD computes the complete gradient $\nabla_\theta y \in \mathbb{R}^p$ in at most $c \cdot T_{\text{eval}}$ operations (with $c \le 5$), completely independent of $p$ (Griewank & Walther, 2008).*

In `adjointAD.ts`, the dual tape records exact local partials for `+`, `-`, `*`, `/`, `exp`, `log`, `sqrt`, `pow`, `max`, `normCDF` ($\Phi'(z) = \phi(z)$), propagating $\bar{v}$ backward in a single reverse pass.

---

## 5. Implementation Status & Unified Greeks Surface (`greeks.ts`)

| Symbol / Engine | Mathematical Coverage | Runtime Realization |
| :--- | :--- | :--- |
| `exactSampling.ts` | Exact GBM, exact CIR non-central $\chi^2$, Box–Muller | Production implemented & tested |
| `broadieKaya.ts` | Exact Heston conditional $(v_T, \int v_s\,ds, \ln S_T)$ | Production implemented (series + asymptotic Bessel $I_\nu$) |
| `differentiableMC.ts` | Pathwise, Likelihood Ratio, Hybrid sensitivity estimators | Production implemented (`Delta, Gamma, Vega, Rho, Theta, Vanna, Volga`) |
| `adjointAD.ts` | Reverse-mode dynamic computation tape | Production implemented; $O(1)$ w.r.t. $p$ |
| `roughVolatility.ts` | Hybrid Volterra / Cholesky rough Bergomi | Implemented; surpassed by $O(MN)$ `spectralRoughVol.ts` in `advanced/` |
| `executor.ts` & `workerBridge.ts` | Chunked async/sync executor & Web Worker orchestrator | Production implemented; uses Xoshiro128** & topological AST/JIT |

---

## References (APA 7th Edition)

- Broadie, M., & Glasserman, P. (1996). Estimating security price derivatives using simulation. *Management Science*, *42*(2), 269–285. https://doi.org/10.1287/mnsc.42.2.269
- Broadie, M., & Kaya, Ö. (2006). Exact simulation of stochastic volatility and other affine jump diffusion processes. *Operations Research*, *54*(2), 217–231. https://doi.org/10.1287/opre.1050.0247
- Cox, J. C., Ingersoll, J. E., & Ross, S. A. (1985). A theory of the term structure of interest rates. *Econometrica*, *53*(2), 385–407. https://doi.org/10.2307/1911242
- Feller, W. (1951). Two singular diffusion problems. *The Annals of Mathematics*, *54*(1), 173–182. https://doi.org/10.2307/1969318
- Glynn, P. W. (1990). Likelihood ratio gradient estimation for stochastic systems. *Communications of the ACM*, *33*(10), 75–84. https://doi.org/10.1145/84537.84552
- Griewank, A., & Walther, A. (2008). *Evaluating derivatives: Principles and techniques of algorithmic differentiation* (2nd ed.). Society for Industrial and Applied Mathematics. https://doi.org/10.1137/1.9780898717761
- Karatzas, I., & Shreve, S. E. (1991). *Brownian motion and stochastic calculus* (2nd ed.). Springer. https://doi.org/10.1007/978-1-4612-0949-2
