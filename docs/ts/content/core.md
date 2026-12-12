# `@quanteon/core` — Core Simulation, Statistics, Risk & Systems Engine

`@quanteon/core` is the pure-TypeScript mathematical backbone of Quanteon (`packages/core/src/`). It provides deterministic PRNGs, continuous and discrete probability distributions, online Welford statistics, variance reduction, Quasi-Monte Carlo, exact SDE sampling, Differentiable Monte Carlo (Pathwise, Likelihood Ratio, and AAD), risk analytics, global sensitivity analysis, expression parsing/JIT compilation, SIMD vectorization, and zero-copy `SharedArrayBuffer` memory pools.

## Simulation Execution Pipeline

```mermaid
flowchart LR
    A[Seed / Xoshiro256** or QMC Sobol/Halton] --> B[Variance Reduction: Control Variates / IS / Antithetic]
    B --> C[Exact / Differentiable SDE Sampler]
    C --> D[Expression AST / Tiered JIT Evaluator]
    D --> E[Online Welford StatisticalAccumulator]
    E --> F[Risk VaR/CVaR/GPD & Sobol Sensitivity]
    E --> G[Adaptive SPRT Early Stopping]
```

---

## 1. Random Number Generation (`src/random/rng.ts`)

Implements 64-bit **Xoshiro256\*\*** seeded via **SplitMix64** for both numeric and string seeds, producing reproducible IEEE-754 uniform variates in $[0, 1)$ with period $2^{256} - 1$:

$$s_{\text{out}} = \operatorname{rotl}(s_1 \cdot 5, 7) \cdot 9 \pmod{2^{64}}$$

Normal variates are generated via Box-Muller transform and accelerated batch routines (`simdUniformBatch`, `simdNormalBatch`).

---

## 2. Probability Distributions (`src/distributions/`)

| File | Contents |
| --- | --- |
| `continuous.ts` | Normal, LogNormal, Uniform, Exponential, Gamma (Marsaglia-Tsang), Beta, Student-$t$, Weibull, Triangular, Cauchy, Laplace, Pareto, Chi-Squared |
| `discrete.ts` | Bernoulli, Binomial, Poisson, Geometric, Negative Binomial, Hypergeometric, Discrete Uniform |
| `mathUtils.ts` | Lanczos $\log \Gamma(z)$, regularized incomplete Gamma $P(a, x)$, regularized incomplete Beta $I_x(a, b)$, Acklam inverse normal CDF $\Phi^{-1}(p)$ |
| `index.ts` | Distribution registry (`getDistribution`, `validateDistributionParameters`) |

---

## 3. Online Statistics (`src/statistics/accumulator.ts`)

`StatisticalAccumulator` implements **Terriberry / Welford's one-pass numerically stable algorithm** for online moments up to 4th order without catastrophic cancellation:

$$\delta = x_n - \mu_{n-1}, \quad \mu_n = \mu_{n-1} + \frac{\delta}{n}, \quad M_{2,n} = M_{2,n-1} + \delta (x_n - \mu_n)$$

Excess kurtosis and skewness are derived from $M_3$ and $M_4$:

$$\gamma_1 = \frac{\sqrt{n} M_3}{M_2^{3/2}}, \qquad \gamma_2 = \frac{n M_4}{M_2^2} - 3$$

Histograms use the **Freedman-Diaconis rule** for optimal bin width $h = 2 \cdot \operatorname{IQR}(x) \cdot n^{-1/3}$.

---

## 4. Sampling, Variance Reduction & QMC (`src/sampling/`)

### 4.1 Quasi-Monte Carlo (`quasiMonteCarlo.ts`)
- **Sobol Sequences**: Joe-Kuo direction numbers with Gray-code stepping ($O(1)$ per sample).
- **Halton & Faure Sequences**: Radical-inverse base-$p$ low-discrepancy sequences.
- **Owen Scrambling & Random Digital Shifts**: Nested uniform scrambling yielding unbiased RQMC estimators with convergence $O(N^{-3/2} (\log N)^{(d-1)/2})$ for smooth integrands.
- **Discrepancy Diagnostics**: Star discrepancy $D_N^*$ (`starDiscrepancy`) and $L_2$ discrepancy (`l2Discrepancy`).

### 4.2 Variance Reduction (`varianceReduction.ts`)
- **Control Variates (`ControlVariateEstimator`)**: Given a payoff $Y$ and control $C$ with known expectation $\mathbb{E}[C]$, the optimal coefficient is:
  $$\beta^* = \frac{\operatorname{Cov}(Y, C)}{\operatorname{Var}(C)}, \qquad \hat{Y}_{\text{CV}} = Y - \beta^* (C - \mathbb{E}[C])$$
  achieving variance reduction factor $(1 - \rho_{YC}^2)^{-1}$.
- **Cross-Entropy Importance Sampling (`CrossEntropyImportanceSampler`, `GaussianMixtureProposal`)**: Iteratively minimizes KL divergence $D_{\text{KL}}(q^* \| q_\theta)$ toward the zero-variance importance distribution.
- **Stratified Neyman Allocation (`computeNeymanAllocation`)**: Optimal sample allocation across strata $h \in \{1, \dots, H\}$:
  $$n_h^* = N \frac{W_h \sigma_h / c_h}{\sum_{k=1}^H W_k \sigma_k / c_k}$$

### 4.3 Adaptive Sampling (`adaptiveSampling.ts`)
- **Sequential Probability Ratio Test (SPRT)** for early stopping once confidence interval half-width meets tolerance $\epsilon$.
- **Multi-Fidelity Monte Carlo (MFMC)** combining coarse-grid and fine-grid estimators.

---

## 5. Exact Simulation & Differentiable Monte Carlo (`src/engine/`)

| File | Mathematical Formulation |
| --- | --- |
| `exactSampling.ts` | **Exact GBM**: $S_T = S_0 \exp\!\left((\mu - \tfrac{1}{2}\sigma^2)T + \sigma \sqrt{T} Z\right)$ (zero discretization bias); **Exact CIR** via non-central $\chi^2$ sampling |
| `broadieKaya.ts` | **Broadie-Kaya Exact Heston**: Exact conditional sampling of variance $v_t \mid v_s$ and integrated variance $\int_s^t v_u\,du$ via Fourier inversion |
| `roughVolatility.ts` | Hybrid Volterra / Cholesky rough Bergomi path generator |
| `differentiableMC.ts` | **Pathwise Derivatives** ($\Delta = e^{-rT}\mathbf{1}_{S_T > K}\frac{S_T}{S_0}$), **Likelihood Ratio / Score Function** ($\frac{\partial}{\partial \theta}\mathbb{E}[f(S_T)] = \mathbb{E}[f(S_T)\nabla_\theta \log p_\theta(S_T)]$), **Hybrid Greeks**, and **AAD** |
| `adjointAD.ts` | Reverse-mode tape-based Adjoint Algorithmic Differentiation computing all sensitivities in a single backward sweep |
| `greeks.ts` | Unified Greeks interface ($\Delta, \Gamma, \nu, \rho, \Theta$, Vanna, Volga) and finite-difference verification (`verifyGreeksFD`) |
| `executor.ts` & `workerBridge.ts` | Main simulation orchestrator and Web Worker message bridge |

---

## 6. Risk & Sensitivity Analysis (`src/risk/`, `src/sensitivity/`)

### Risk (`src/risk/`)
- **Value-at-Risk (`var.ts`)**: Historical, Parametric, and Bootstrap CI VaR at confidence $\alpha$: $\operatorname{VaR}_\alpha(L) = \inf\{l \in \mathbb{R} : P(L > l) \le 1 - \alpha\}$.
- **Conditional VaR / Expected Shortfall (`cvar.ts`)**: $\operatorname{CVaR}_\alpha(L) = \mathbb{E}[L \mid L \ge \operatorname{VaR}_\alpha(L)]$.
- **Extreme Value Theory (`tail.ts`)**: Hill tail-index estimator and Peaks-Over-Threshold Generalized Pareto Distribution (GPD) fitting:
  $$G_{\xi, \beta}(y) = 1 - \left(1 + \frac{\xi y}{\beta}\right)^{-1/\xi}$$
- **Scenario Engine (`scenarios.ts`)**: Multi-scenario stress testing and cross-scenario rank correlation comparison (`ScenarioComparisonMetrics`).

### Sensitivity (`src/sensitivity/`)
- **One-At-A-Time (`oat.ts`)** & **Tornado Charts (`tornado.ts`)**.
- **Rank & Partial Correlations (`correlation.ts`)**: Pearson $r$, Spearman $\rho$, Kendall $\tau$, and partial correlation matrices.
- **Sobol Global Sensitivity (`sobol.ts`)**: Saltelli estimator for first-order $S_i = \frac{\operatorname{Var}(\mathbb{E}[Y \mid X_i])}{\operatorname{Var}(Y)}$ and total-effect $S_{Ti} = 1 - \frac{\operatorname{Var}(\mathbb{E}[Y \mid X_{\sim i}])}{\operatorname{Var}(Y)}$ indices.

---

## 7. Expression Engine, JIT, SIMD, Zero-Copy Memory & Distributed Execution

| Module | Key Files | Purpose |
| --- | --- | --- |
| **Expression Parser** | `src/expression/parser.ts` | Safe recursive-descent math parser (no `eval`), topological dependency sort (`solveExpressionOrder`) with cycle detection |
| **Tiered JIT** | `src/jit/expressionJIT.ts`, `jitIntegration.ts` | Adaptive AST interpreter $\to$ specialized hot-path JS compilation (`JITEvaluator`) |
| **SIMD Acceleration** | `src/simd/simd.ts` | Vectorized `simdDot`, `simdMatVecMul`, `simdQuadraticForm`, `simdWelfordBatch`, `simdUniformBatch`, `simdNormalBatch` |
| **Zero-Copy Memory** | `src/memory/zeroCopy.ts` | `Float64ArrayPool`, lock-free `RingBuffer` using `Atomics` on `SharedArrayBuffer`, structured `SimulationBatchLayout` |
| **Distributed Pool** | `src/distributed/workerPool.ts`, `distributedExecutor.ts` | Multi-worker work-stealing scheduler for parallel Monte Carlo batches |
| **Profiling** | `src/profiling/benchmarks.ts`, `index.ts`, `telemetry.ts` | Microbenchmarking, flamegraph spans, and auto-tuning of batch size & backend selection |
| **Experiments** | `src/experiments/` | Experiment model manager (`manager.ts`), comparison (`comparison.ts`), IndexedDB store (`store.ts`), and example templates |
