# Chapter 6 — Portfolio Optimization, Robust Allocation, Graph, Deep & MPC

`packages/core/src/portfolio/` implements a six-tier pure-TypeScript quantitative allocation suite without external C/Fortran QP solvers (matching the OSQP-free `qallocation` Rust crate). Let $\mathbf{w} \in \Delta^n = \{ \mathbf{w} \in \mathbb{R}^n : \mathbf{1}^\top \mathbf{w} = 1,\; \mathbf{w} \ge \mathbf{0} \}$ denote long-only simplex portfolio weights (or box-constrained bounds $l_i \le w_i \le u_i$), $\boldsymbol{\mu} \in \mathbb{R}^n$ expected returns, and $\boldsymbol{\Sigma} \in \mathbb{S}_{++}^n$ the symmetric positive-definite covariance matrix.

```mermaid
flowchart TD
    IN["Inputs: Expected Returns mu, Covariance Sigma, Returns Panel R, Factors B"] --> C1["Tier 1: Classical Convex Objectives\nMV, GMV, MaxSharpe, CVaR, Risk Parity, MaxDiv, Entropy"]
    IN --> C2["Tier 2: Distributionally Robust\nBox, Ellipsoidal, Wasserstein, KL, Factor Ambiguity"]
    IN --> C3["Tier 3: Graph & Hierarchical\nDistance d_ij, Seriation, HRP Bisection, Louvain Centrality"]
    IN --> C4["Tier 4: Deep Allocators\nPure-TS Tensor, MLP / LSTM / Attention, Diff Sharpe Loss"]
    IN --> C5["Tier 5: Multi-Period MPC\nCoupled Horizon + Linear / Quadratic / Almgren-Chriss TC"]
    IN --> C6["Tier 6: Alternative Risk Premia\nOLS Factor Builder, Tilts, Timing, ESG, Rolling BT"]
    C1 & C2 & C3 & C4 & C5 & C6 --> W["Optimal Feasible Weights w* in Simplex Delta^n"]
```

---

## 1. Classical Convex & Risk-Based Objectives (`src/portfolio/objectives/`)

### 1.1 Mean–Variance, KKT Conditions & Analytical Minimum Variance

Markowitz's (1952) convex quadratic program trades expected return $\mathbf{w}^\top \boldsymbol{\mu}$ against variance $\mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w}$ under risk aversion $\lambda > 0$:

$$\min_{\mathbf{w} \in \mathcal{W}} \frac{\lambda}{2} \mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w} - \mathbf{w}^\top \boldsymbol{\mu}$$

Because $\boldsymbol{\Sigma} \succ 0$, the objective is **strictly convex**, guaranteeing a unique global minimizer $\mathbf{w}^*$ characterized by the Karush–Kuhn–Tucker (KKT) first-order optimality conditions:

$$\lambda \boldsymbol{\Sigma} \mathbf{w}^* - \boldsymbol{\mu} + \nu \mathbf{1} - \boldsymbol{\alpha}_{\text{lo}} + \boldsymbol{\alpha}_{\text{hi}} = \mathbf{0}, \qquad \alpha_{\text{lo},i}(l_i - w_i^*) = 0, \quad \alpha_{\text{hi},i}(w_i^* - u_i) = 0, \quad \boldsymbol{\alpha} \ge \mathbf{0}$$

For the unconstrained-sign **Global Minimum Variance (GMV)** portfolio (`minVariance.ts`) minimizing $\frac{1}{2}\mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w}$ subject to $\mathbf{1}^\top \mathbf{w} = 1$, stationarity gives $\boldsymbol{\Sigma}\mathbf{w} = \nu\mathbf{1}$, yielding the closed form:

$$\mathbf{w}_{\text{GMV}} = \frac{\boldsymbol{\Sigma}^{-1}\mathbf{1}}{\mathbf{1}^\top \boldsymbol{\Sigma}^{-1}\mathbf{1}}$$

### 1.2 Maximum Sharpe Ratio (`maxSharpe.ts`)

Maximizing $\operatorname{SR}(\mathbf{w}) = \frac{\mathbf{w}^\top(\boldsymbol{\mu} - r_f\mathbf{1})}{\sqrt{\mathbf{w}^\top \boldsymbol{\Sigma} \mathbf{w}}}$ over $\mathbf{w} \in \Delta^n$ is fractional non-convex in $\mathbf{w}$, but reduces via the **Charnes–Cooper perspective transformation** $\mathbf{y} = \mathbf{w} / (\mathbf{w}^\top(\boldsymbol{\mu} - r_f\mathbf{1})), \; \kappa = (\mathbf{w}^\top(\boldsymbol{\mu} - r_f\mathbf{1}))^{-1} > 0$ to an equivalent strictly convex QP whenever $\exists \mathbf{w}: \mathbf{w}^\top\boldsymbol{\mu} > r_f$:

$$\min_{\mathbf{y} \ge \mathbf{0}} \frac{1}{2}\mathbf{y}^\top \boldsymbol{\Sigma} \mathbf{y} \quad \text{s.t.} \quad (\boldsymbol{\mu} - r_f\mathbf{1})^\top \mathbf{y} = 1, \qquad \mathbf{w}^* = \frac{\mathbf{y}^*}{\mathbf{1}^\top \mathbf{y}^*}$$

### 1.3 Rockafellar–Uryasev Linear/Convex CVaR Formulation (`cvar.ts`)

Let $\{\mathbf{r}_s\}_{s=1}^S$ denote return scenarios. Minimizing empirical Conditional Value-at-Risk at confidence $\alpha \in (0, 1)$ directly over quantile order statistics is nonsmooth. Rockafellar and Uryasev (2000) proved a fundamental variational equivalence:

$$\operatorname{CVaR}_\alpha(\mathbf{w}) = \min_{\zeta \in \mathbb{R}} F_\alpha(\mathbf{w}, \zeta), \qquad F_\alpha(\mathbf{w}, \zeta) = \zeta + \frac{1}{(1 - \alpha)S} \sum_{s=1}^{S} \max\!\left(0,\, -\mathbf{w}^\top \mathbf{r}_s - \zeta\right)$$

**Theorem 6.1 (Rockafellar–Uryasev, 2000).** *$F_\alpha(\mathbf{w}, \zeta)$ is jointly convex and continuously differentiable (smoothable via Huber/hinge approximations) in $(\mathbf{w}, \zeta)$, its minimizer $\zeta^*$ equals $\operatorname{VaR}_\alpha(-\mathbf{w}^\top \mathbf{R})$, and minimizing $F_\alpha(\mathbf{w}, \zeta)$ simultaneously minimizes portfolio $\operatorname{CVaR}_\alpha$.*

### 1.4 Euler's Theorem & Equal Risk Contribution / Risk Parity (`riskParity.ts`)

Because portfolio volatility $\sigma(\mathbf{w}) = \sqrt{\mathbf{w}^\top \boldsymbol{\Sigma}\mathbf{w}}$ is positively homogeneous of degree $1$ ($\sigma(\lambda\mathbf{w}) = \lambda\sigma(\mathbf{w})$ for $\lambda > 0$), **Euler's Homogeneous Function Theorem** decomposes total portfolio risk additively:

$$\sigma(\mathbf{w}) = \sum_{i=1}^{n} w_i \frac{\partial \sigma}{\partial w_i} = \sum_{i=1}^{n} \operatorname{RC}_i, \qquad \operatorname{RC}_i = \frac{w_i (\boldsymbol{\Sigma}\mathbf{w})_i}{\sqrt{\mathbf{w}^\top \boldsymbol{\Sigma}\mathbf{w}}}$$

Maillard, Roncalli, and Teïletche (2010) proved that Equal Risk Contribution ($\operatorname{RC}_i = b_i \sigma(\mathbf{w})$ with budget $b_i > 0, \sum b_i = 1$, defaulting to $b_i = 1/n$) is the unique solution to the strictly convex logarithmic-barrier problem (Spinu, 2013):

$$\min_{\mathbf{x} > \mathbf{0}} \frac{1}{2}\mathbf{x}^\top \boldsymbol{\Sigma}\mathbf{x} - \sum_{i=1}^{n} b_i \ln x_i, \qquad \mathbf{w}^* = \frac{\mathbf{x}^*}{\mathbf{1}^\top \mathbf{x}^*}$$

### 1.5 Maximum Diversification & Entropy Regularization (`maxDiversification.ts`, `entropy.ts`)

- **Diversification Ratio** (Choueifaty & Coignard, 2008): $\max_{\mathbf{w} \in \Delta^n} \operatorname{DR}(\mathbf{w}) = \frac{\mathbf{w}^\top \boldsymbol{\sigma}}{\sqrt{\mathbf{w}^\top \boldsymbol{\Sigma}\mathbf{w}}}$, maximizing weighted average asset volatility divided by total portfolio volatility.
- **Entropy Allocation**: Adds Shannon entropy $-\sum_i w_i \ln w_i$ or Tsallis-$q$ entropy $\frac{1}{q-1}(1 - \sum_i w_i^q)$ to prevent weight concentration without arbitrary hard caps.

---

## 2. Distributionally Robust Optimization (`src/portfolio/robust/`)

Sample estimates $(\hat{\boldsymbol{\mu}}, \hat{\boldsymbol{\Sigma}})$ suffer severe estimation error. Distributionally Robust Optimization (DRO) solves a **minimax game** over an uncertainty/ambiguity set $\mathcal{U}$:

$$\max_{\mathbf{w} \in \mathcal{W}} \min_{\mathbb{P} \in \mathcal{U}} \mathbb{E}_{\mathbb{P}}[\text{Utility}(\mathbf{w}, \mathbf{R})]$$

Via strong convex duality, every ambiguity set in `src/portfolio/robust/` reduces to an explicit tractable norm or risk penalty solved by `RobustProjectedGradientSolver` and `RobustFrankWolfeSolver`:

| Module | Ambiguity Set $\mathcal{U}$ | Tractable Dual Reformulation Penalty | Reference Literature |
| :--- | :--- | :--- | :--- |
| `boxAmbiguitySet.ts` | $\|\boldsymbol{\mu} - \hat{\boldsymbol{\mu}}\|_\infty \le \boldsymbol{\delta}$ | $\mathbf{w}^\top\hat{\boldsymbol{\mu}} - \sum_i \delta_i |w_i|$ ($L_1$ uncertainty shrinkage) | Ben-Tal et al. (2009) |
| `ellipsoidalAmbiguitySet.ts` | $(\boldsymbol{\mu} - \hat{\boldsymbol{\mu}})^\top \Sigma_\mu^{-1}(\boldsymbol{\mu} - \hat{\boldsymbol{\mu}}) \le \kappa^2$ | $\mathbf{w}^\top\hat{\boldsymbol{\mu}} - \kappa\sqrt{\mathbf{w}^\top\Sigma_\mu \mathbf{w}}$ (SOCP) | Goldfarb & Iyengar (2003) |
| `wassersteinAmbiguitySet.ts` | $W_p(\mathbb{P}, \hat{\mathbb{P}}_N) \le \varepsilon$ | Empirical expectation $-\varepsilon\|\mathbf{w}\|_{q}$ where $\frac{1}{p}+\frac{1}{q}=1$ | Esfahani & Kuhn (2018); Blanchet et al. (2022) |
| `klDivergenceAmbiguitySet.ts` | $D_{\text{KL}}(\mathbb{P} \| \hat{\mathbb{P}}) \le \eta$ | $\mathbf{w}^\top\hat{\boldsymbol{\mu}} - \sqrt{2\eta}\,\sigma_p(\mathbf{w})$ (entropic risk bound) | Glasserman & Xu (2014) |
| `factorModelAmbiguitySet.ts` | Ambiguity on factor loadings $B$ and $\Sigma_F$ | Structured systematic worst-case bound | Goldfarb & Iyengar (2003) |

---

## 3. Graph Theory & Hierarchical Allocation (`src/portfolio/graph/`)

### 3.1 Correlation Metric & López de Prado HRP (`hierarchicalClustering.ts`, `hrp.ts`)

Sample covariance inversion amplifies estimation noise proportional to condition number $\kappa(\boldsymbol{\Sigma}) = \lambda_{\max}/\lambda_{\min}$. **Hierarchical Risk Parity (HRP)** (López de Prado, 2016) avoids matrix inversion entirely in three stages:

1. **Metric Tree Clustering**: Transform Pearson correlation $\rho_{ij} \in [-1, 1]$ into a proper Euclidean metric space:
   $$d_{ij} = \sqrt{\frac{1}{2}(1 - \rho_{ij})} \in [0, 1], \qquad \tilde{d}_{ij} = \|\mathbf{d}_i - \mathbf{d}_j\|_2$$
   satisfying non-negativity, symmetry, and the triangle inequality, then build a hierarchical dendrogram via single/ward/average linkage.
2. **Quasi-Diagonalization (Seriation)**: Reorder covariance rows/columns along dendrogram leaves so correlated assets sit contiguously near the diagonal.
3. **Recursive Inverse-Variance Bisection**: Recursively split clusters into $(L, R)$ with cluster variances $v_L = \tilde{\mathbf{w}}_L^\top \Sigma_L \tilde{\mathbf{w}}_L$ (evaluated using inverse-variance weights $\tilde{w}_i \propto 1/\Sigma_{ii}$), updating allocations via:
   $$\alpha = 1 - \frac{v_L}{v_L + v_R} = \frac{v_R}{v_L + v_R}, \qquad \mathbf{w}_L \leftarrow \alpha\,\mathbf{w}_L, \quad \mathbf{w}_R \leftarrow (1 - \alpha)\,\mathbf{w}_R$$

### 3.2 Louvain Community Detection & Centrality Penalty (`graphAllocation.ts`, `clusteringAllocation.ts`)

Constructs weighted asset correlation graphs $G = (V, E, A)$, maximizes **Newman–Girvan modularity** (Blondel et al., 2008):

$$Q = \frac{1}{2m} \sum_{i,j} \left[A_{ij} - \frac{k_i k_j}{2m}\right] \delta(c_i, c_j)$$

via iterative greedy community passes, and allocates risk across communities while down-weighting systemic eigenvector-centrality hubs.

---

## 4. Deep Neural Allocators (`src/portfolio/deep/`)

Built upon a zero-dependency automatic-differentiation `Tensor` engine (`tensor.ts`) supporting `matmul`, `ReLU`/`Tanh`/`GELU`, `layerNorm`, `softmax` (guaranteeing $\mathbf{w} \in \Delta^n$ identically at every forward pass), Xavier/He initialization, and Adam updates (`model.ts`, `allocation.ts`):

- **Architectures (`PortfolioModel`)**: Multi-Layer Perceptron (`MLP`), Long Short-Term Memory (`LSTM`), Multi-Head Scaled Dot-Product Self-Attention (`dot(Q, K^T)/sqrt(d_k)`), and variance-weighted `ModelEnsemble`.
- **Differentiable Sharpe Loss** (Moody & Saffell, 2001): Optimizes network weights $\theta$ end-to-end by minimizing negative batch Sharpe ratio $-\frac{\operatorname{mean}(R_p(\theta))}{\operatorname{std}(R_p(\theta)) + \epsilon}$ directly rather than intermediate return-MSE error.

---

## 5. Multi-Period MPC & Alternative Risk Premia (`src/portfolio/mpc/`, `src/portfolio/riskPremia/`)

### 5.1 Model Predictive Control (MPC) Rebalancing (`mpc/`)

Solves a coupled finite-horizon stochastic control problem over periods $t = 1, \dots, H$ accounting for transaction friction (`transactionCosts.ts`):

$$\max_{\mathbf{w}_1, \dots, \mathbf{w}_H \in \mathcal{W}} \sum_{t=1}^{H} \left[ \mathbf{w}_t^\top \hat{\boldsymbol{\mu}}_t - \frac{\lambda}{2} \mathbf{w}_t^\top \hat{\boldsymbol{\Sigma}}_t \mathbf{w}_t - c_1 \|\mathbf{w}_t - \mathbf{w}_{t-1}\|_1 - (\mathbf{w}_t - \mathbf{w}_{t-1})^\top \Lambda (\mathbf{w}_t - \mathbf{w}_{t-1}) \right]$$

applying receding-horizon execution (implementing $\mathbf{w}_1^*$ and re-optimizing at $t+1$ as forecasts update).

### 5.2 Factor Risk Premia Engine (`riskPremia/`)

Given $K$ systematic style/macro factors $\mathbf{f}_t \in \mathbb{R}^K$, `factorModelBuilder.ts` estimates asset returns $\mathbf{r}_t = \boldsymbol{\alpha} + B \mathbf{f}_t + \boldsymbol{\varepsilon}_t$ via OLS ($B = \operatorname{Cov}(\mathbf{r}, \mathbf{f}) \boldsymbol{\Sigma}_F^{-1}$), decomposing total portfolio variance cleanly into systematic and idiosyncratic risk (`decomposePortfolioRisk`):

$$\boldsymbol{\Sigma} = B \boldsymbol{\Sigma}_F B^\top + D, \qquad \sigma_p^2 = \underbrace{(B^\top \mathbf{w})^\top \boldsymbol{\Sigma}_F (B^\top \mathbf{w})}_{\text{Systematic Factor Variance}} + \underbrace{\sum_{i=1}^{n} w_i^2 D_{ii}}_{\text{Idiosyncratic Variance}}$$

`riskPremiaOptimizer.ts` and `riskPremiaBacktester.ts` support single-factor (`momentum`, `value`, `carry`, `quality`, `low-vol`) and `multi-factor` tilts with `FactorTimingSignal`, hard ESG exclusions, turnover limits, and periodic rolling out-of-sample backtesting.

---

## References (APA 7th Edition)

- Ben-Tal, A., El Ghaoui, L., & Nemirovski, A. (2009). *Robust optimization*. Princeton University Press. https://doi.org/10.1515/9781400831050
- Blanchet, J., Chen, L., & Zhou, X. Y. (2022). Distributionally robust mean–variance portfolio selection with Wasserstein distances. *Management Science*, *68*(9), 6382–6410. https://doi.org/10.1287/mnsc.2021.4155
- Blondel, V. D., Guillaume, J.-L., Lambiotte, R., & Lefebvre, E. (2008). Fast unfolding of communities in large networks. *Journal of Statistical Mechanics: Theory and Experiment*, *2008*(10), Article P10008. https://doi.org/10.1088/1742-5468/2008/10/P10008
- Choueifaty, Y., & Coignard, Y. (2008). Toward maximum diversification. *The Journal of Portfolio Management*, *35*(1), 40–51. https://doi.org/10.3905/JPM.2008.35.1.40
- Esfahani, P. M., & Kuhn, D. (2018). Data-driven distributionally robust optimization using the Wasserstein metric: Performance guarantees and tractable reformulations. *Mathematical Programming*, *171*(1–2), 115–166. https://doi.org/10.1007/s10107-017-1172-1
- Glasserman, P., & Xu, X. (2014). Robust risk measurement and model risk. *Quantitative Finance*, *14*(1), 29–58. https://doi.org/10.1080/14697688.2013.822989
- Goldfarb, D., & Iyengar, G. (2003). Robust portfolio selection problems. *Mathematics of Operations Research*, *28*(1), 1–38. https://doi.org/10.1287/moor.28.1.1.14260
- López de Prado, M. (2016). Building diversified portfolios that outperform out of sample. *The Journal of Portfolio Management*, *42*(4), 59–69. https://doi.org/10.3905/jpm.2016.42.4.059
- Maillard, S., Roncalli, T., & Teïletche, J. (2010). The properties of equally weighted risk contribution portfolios. *The Journal of Portfolio Management*, *36*(4), 60–70. https://doi.org/10.3905/jpm.2010.36.4.060
- Markowitz, H. (1952). Portfolio selection. *The Journal of Finance*, *7*(1), 77–91. https://doi.org/10.2307/2975974
- Moody, J., & Saffell, M. (2001). Learning to trade via direct reinforcement. *IEEE Transactions on Neural Networks*, *12*(4), 875–889. https://doi.org/10.1109/72.935097
- Rockafellar, R. T., & Uryasev, S. (2000). Optimization of conditional value-at-risk. *Journal of Risk*, *2*(3), 21–41. https://doi.org/10.21314/JOR.2000.038
- Spinu, F. (2013). An algorithm for computing risk parity weights. *SSRN Electronic Journal*. https://doi.org/10.2139/ssrn.2297383
