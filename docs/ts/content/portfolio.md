# Portfolio Optimization Engine (`@quanteon/core/portfolio`)

The portfolio optimization subsystem spans five methodological tiers beyond classical Markowitz mean-variance: **Classical Convex Objectives**, **Distributionally Robust Optimization**, **Graph & Hierarchical Allocation**, **Deep Learning Allocators**, **Multi-Period MPC**, and **Alternative Risk Premia**.

## Architecture Overview

```mermaid
flowchart TD
    IN[Returns μ, Covariance Σ, Factor Model B] --> OBJ[Classical Objectives: MV, CVaR, RP, MaxDiv, Entropy, MaxSharpe]
    IN --> ROB[Robust Optimization: Box, Ellipsoidal, Wasserstein, KL, Factor]
    IN --> GRP[Graph & HRP: Distance Matrix, Seriation, Louvain, Centrality]
    IN --> DEEP[Deep Allocators: Tensor, MLP / LSTM / Attention + Softmax]
    IN --> MPC[Multi-Period MPC: Coupled Trajectory + Transaction Costs]
    IN --> RP[Alternative Risk Premia: Factor-Tilt, Timing Signals, ESG, Rolling BT]
    OBJ & ROB & GRP & DEEP & MPC & RP --> W[Optimal Simplex Weights w*]
```

---

## 1. Classical Objectives (`src/portfolio/objectives/`)

| File | Mathematical Objective |
| --- | --- |
| `meanVariance.ts` | $\min_w \frac{\lambda}{2} w^T \Sigma w - \mu^T w$ |
| `minVariance.ts` | Analytical GMV: $w^* = \frac{\Sigma^{-1} \mathbf{1}}{\mathbf{1}^T \Sigma^{-1} \mathbf{1}}$ |
| `maxSharpe.ts` | $\max_w \frac{w^T \mu - r_f}{\sqrt{w^T \Sigma w}}$ |
| `cvar.ts` | Rockafellar-Uryasev formulation: $\min_{w, \zeta} \zeta + \frac{1}{(1-\alpha)S}\sum_{s=1}^S \max(0, -w^T r_s - \zeta)$ |
| `riskParity.ts` | Equal Risk Contribution: $w_i (\Sigma w)_i = \frac{1}{N} w^T \Sigma w \;\; \forall i$ |
| `maxDiversification.ts` | $\max_w \operatorname{DR}(w) = \frac{w^T \sigma}{\sqrt{w^T \Sigma w}}$ |
| `entropy.ts` | Shannon ($-\sum w_i \ln w_i$) and Tsallis entropy regularization for weight diversification |
| `maxReturn.ts` | Return maximization subject to volatility / CVaR risk budget |

---

## 2. Robust Optimization (`src/portfolio/robust/`)

Protects against parameter estimation error via minimax optimization:

$$\max_{w \in \mathcal{W}} \min_{(\mu, \Sigma) \in \mathcal{U}} \left( w^T \mu - \frac{\lambda}{2} w^T \Sigma w \right)$$

| File | Ambiguity Set $\mathcal{U}$ | Worst-Case Penalty |
| --- | --- | --- |
| `boxAmbiguitySet.ts` | $\|\mu - \hat{\mu}\|_\infty \le \delta$ | $-\sum_i \delta_i |w_i|$ |
| `ellipsoidalAmbiguitySet.ts` | $(\mu - \hat{\mu})^T \Sigma_\mu^{-1} (\mu - \hat{\mu}) \le \kappa^2$ | $-\kappa \sqrt{w^T \Sigma_\mu w}$ |
| `wassersteinAmbiguitySet.ts` | $W_p(\mathbb{P}, \hat{\mathbb{P}}_N) \le \varepsilon$ | $-\varepsilon \|w\|_q$ (dual norm regularization) |
| `klDivergenceAmbiguitySet.ts` | $D_{\text{KL}}(\mathbb{P} \| \hat{\mathbb{P}}) \le \eta$ | $-\sqrt{2\eta}\, \sigma_p(w)$ |
| `factorModelAmbiguitySet.ts` | Uncertainty on factor loadings $B$ and factor covariance $\Sigma_F$ | Structured systematic worst-case risk |
| `robustSolvers.ts` | `RobustProjectedGradientSolver`, `RobustFrankWolfeSolver`, `RobustSolverFactory` | Simplex + box constraint projection |

---

## 3. Graph-Based & Hierarchical Allocation (`src/portfolio/graph/`)

- **Correlation Distance (`hierarchicalClustering.ts`)**: Converts asset correlation $\rho_{ij}$ into a proper metric space:
  $$d_{ij} = \sqrt{\frac{1}{2}(1 - \rho_{ij})}$$
- **Hierarchical Risk Parity (`hrp.ts`)**: Three-stage López de Prado algorithm: (1) tree clustering, (2) quasi-diagonalization seriation, (3) recursive inverse-variance bisection:
  $$\alpha = 1 - \frac{v_{\text{left}}}{v_{\text{left}} + v_{\text{right}}}, \qquad w_{\text{left}} \leftarrow \alpha w_{\text{left}}, \quad w_{\text{right}} \leftarrow (1 - \alpha) w_{\text{right}}$$
- **Graph Centrality & Community Detection (`graphAllocation.ts`, `clusteringAllocation.ts`)**: Builds correlation graphs, detects communities via Louvain modularity maximization, and penalizes high-centrality systemic hubs.

---

## 4. Deep Learning Allocators (`src/portfolio/deep/`)

| File | Description |
| --- | --- |
| `tensor.ts` | Pure-TypeScript `Tensor` engine: `matmul`, `add`, `activation` (ReLU/Tanh/GELU), `softmax`, `dropout`, `layerNorm`, Xavier & He initializers |
| `features.ts` | Sliding-window feature extraction, normalization statistics, and risk constraint projection |
| `model.ts` | `PortfolioModel` (MLP, LSTM, and Multi-Head Self-Attention architectures) and `ModelEnsemble` |
| `allocation.ts` | End-to-end differentiable Sharpe-loss training (`trainDeepAllocationModel`) and inference (`predictDeepAllocation`) |

---

## 5. Multi-Period Portfolio Optimization & MPC (`src/portfolio/mpc/`)

Optimizes a coupled multi-period weight trajectory $\{w_1, \dots, w_H\}$ over horizon $H$ accounting for trading friction (`transactionCosts.ts`, `multiPeriod.ts`, `mpcSolver.ts`):

$$\max_{w_1, \dots, w_H \in \mathcal{W}} \sum_{t=1}^{H} \left[ w_t^T \mu_t - \frac{\lambda}{2} w_t^T \Sigma_t w_t - \operatorname{TC}(w_t - w_{t-1}) \right]$$

Supports linear spread costs, quadratic market impact, and Almgren-Chriss permanent + temporary impact schedules.

---

## 6. Alternative Risk Premia (`src/portfolio/riskPremia/`)

- **`factorModelBuilder.ts`**: Constructs $\Sigma = B \Sigma_F B^T + D$, estimates $B, \Sigma_F, \mu_F, D$ via OLS (`estimateFactorModelFromReturns`), standardizes style scores (`standardizeFactorScores`), and decomposes portfolio variance into systematic factor risk contributions and idiosyncratic risk:
  $$\sigma_p^2 = (B^T w)^T \Sigma_F (B^T w) + \sum_{i=1}^N w_i^2 D_{ii}$$
- **`riskPremiaOptimizer.ts`**: Supports `factor-tilt`, `multi-factor`, single-factor premia (`momentum`, `value`, `carry`, `quality`, `low-vol`), `risk-parity`, `minimum-variance`, and `maximum-diversification` with `FactorTimingSignal` integration, hard ESG exclusions, box bounds, and turnover caps.
- **`riskPremiaBacktester.ts`**: Rolling out-of-sample backtest engine (`runRiskPremiaBacktest`) with periodic factor re-estimation, transaction cost accounting, and `RiskPremiaMetrics`.
