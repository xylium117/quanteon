# Chapter 3 — Monte Carlo Integration, Variance Reduction & Quasi-Monte Carlo

This chapter establishes the theoretical foundations and algorithmic realizations of numerical integration, variance reduction, low-discrepancy Quasi-Monte Carlo (QMC) sequences, and sequential adaptive stopping in `packages/core/src/sampling/`.

---

## 1. Monte Carlo Integration & Asymptotic Error Analysis (`strategies.ts`)

Consider the problem of evaluating a $d$-dimensional expectation with respect to uniform probability measure on the unit hypercube $[0, 1)^d$ (to which any joint distribution reduces via quantile or Rosenblatt transformation):

$$I(f) = \int_{[0, 1)^d} f(\mathbf{u})\,d\mathbf{u} = \mathbb{E}[f(\mathbf{U})], \qquad \mathbf{U} \sim \mathcal{U}([0, 1)^d)$$

Under the assumption $f \in L^2([0, 1)^d)$ with variance $\sigma^2 = \operatorname{Var}(f(\mathbf{U})) < \infty$, the **crude Monte Carlo estimator** draws $N$ independent and identically distributed (IID) vectors $\mathbf{U}_1, \dots, \mathbf{U}_N$ and forms:

$$\hat{I}_N(f) = \frac{1}{N} \sum_{i=1}^{N} f(\mathbf{U}_i)$$

**Theorem 3.1 (Unbiasedness & Central Limit Error Bound).** *Under $f \in L^2([0, 1)^d)$:*
1. $\mathbb{E}[\hat{I}_N(f)] = I(f)$ *(unbiasedness)*.
2. $\operatorname{Var}(\hat{I}_N(f)) = \frac{\sigma^2}{N}$, so root-mean-square error scales as $\operatorname{RMSE} = \sigma N^{-1/2}$ *independently of dimension $d$*.
3. By the Lindeberg–Lévy Central Limit Theorem, $\frac{\sqrt{N}(\hat{I}_N(f) - I(f))}{\sigma} \xrightarrow{d} \mathcal{N}(0, 1)$, yielding the asymptotic $(1 - \alpha)$ confidence interval $\hat{I}_N(f) \pm z_{\alpha/2} \frac{s_N}{\sqrt{N}}$.

---

## 2. Classical Variance Reduction Theory (`varianceReduction.ts`, `strategies.ts`)

```mermaid
flowchart TD
    I["Target Integral I = E[f(X)]"] --> S1["Stratified Sampling\nNeyman Optimal n_h*"]
    I --> S2["Latin Hypercube (LHS)\nMarginal Permutation"]
    I --> S3["Antithetic Variates\nCov(f(U), f(1-U)) < 0"]
    I --> S4["Control Variates\nBeta* = Cov(Y, C) / Var(C)"]
    I --> S5["Cross-Entropy Importance Sampling\nMinimize D_KL(q* || q_theta)"]
```

### 2.1 Stratified Sampling & Optimal Neyman Allocation (`computeNeymanAllocation`)

Partition $[0, 1)^d$ into $H$ disjoint measurable strata $\mathcal{A}_1, \dots, \mathcal{A}_H$ with probabilities $W_h = \mathbb{P}(\mathbf{U} \in \mathcal{A}_h)$, conditional means $\mu_h$, and conditional variances $\sigma_h^2$. Drawing $n_h$ independent samples inside stratum $h$ with $\sum_{h=1}^H n_h = N$:

$$\hat{\mu}_{\text{strat}} = \sum_{h=1}^{H} W_h \bar{Y}_h, \qquad \operatorname{Var}(\hat{\mu}_{\text{strat}}) = \sum_{h=1}^{H} \frac{W_h^2 \sigma_h^2}{n_h}$$

**Theorem 3.2 (Law of Total Variance & Neyman Allocation).** *By variance decomposition $\sigma^2 = \sum_h W_h \sigma_h^2 + \sum_h W_h(\mu_h - I)^2$, proportional allocation ($n_h = N W_h$) strictly eliminates between-stratum variance so $\operatorname{Var}(\hat{\mu}_{\text{prop}}) \le \operatorname{Var}(\hat{I}_N)$. Further, minimizing $\sum_h W_h^2 \sigma_h^2 / n_h$ subject to $\sum_h c_h n_h = C$ (with per-stratum sampling cost $c_h$) via Cauchy–Schwarz yields **Neyman–Tschuprow allocation** (Neyman, 1934):*

$$n_h^* = N \frac{W_h \sigma_h / \sqrt{c_h}}{\sum_{k=1}^{H} W_k \sigma_k / \sqrt{c_k}}$$

### 2.2 Latin Hypercube Sampling (LHS)

When $d$ is large, partitioning each coordinate into $K$ intervals requires $K^d$ cells. **Latin Hypercube Sampling** (McKay et al., 1979) stratifies every $1$-dimensional projection simultaneously using $N$ total points. For each coordinate $j \in \{1, \dots, d\}$, generate an independent uniform permutation $\pi_j$ of $\{0, \dots, N-1\}$ and IID uniforms $\xi_{i,j} \sim \mathcal{U}(0, 1)$:

$$U_{i, j} = \frac{\pi_j(i) + \xi_{i,j}}{N}$$

**Theorem 3.3 (Stein's Variance Theorem for LHS).** *Let $f(\mathbf{u}) = f_{\text{add}}(\mathbf{u}) + r(\mathbf{u})$ be the Hoeffding additive decomposition, where $f_{\text{add}}(\mathbf{u}) = \mu + \sum_{j=1}^d f_j(u_j)$ captures all main effects. Under LHS, $\operatorname{Var}(\hat{\mu}_{\text{LHS}}) = \frac{1}{N}\operatorname{Var}(r(\mathbf{U})) + o(N^{-1})$, completely eliminating all additive main-effect variance $\sum_j \operatorname{Var}(f_j)$ asymptotically (Stein, 1987).*

### 2.3 Antithetic Variates

For every uniform draw $\mathbf{U} \in (0, 1)^d$, form its antithetic mirror $\mathbf{U}' = \mathbf{1} - \mathbf{U}$. Because $\mathbf{1} - \mathbf{U} \stackrel{d}{=} \mathbf{U}$, pairing $N/2$ pairs yields:

$$\hat{\mu}_{\text{anti}} = \frac{1}{N} \sum_{i=1}^{N/2} \big(f(\mathbf{U}_i) + f(\mathbf{1} - \mathbf{U}_i)\big), \qquad \operatorname{Var}(\hat{\mu}_{\text{anti}}) = \frac{1}{N}\Big(\sigma^2 + \operatorname{Cov}\big(f(\mathbf{U}), f(\mathbf{1} - \mathbf{U})\big)\Big)$$

Whenever $f$ is coordinate-wise monotonic, Chebyshev's integral inequality proves $\operatorname{Cov}(f(\mathbf{U}), f(\mathbf{1} - \mathbf{U})) \le 0$, guaranteeing strict variance reduction (Hammersley & Handscomb, 1964).

### 2.4 Control Variates (`ControlVariateEstimator`)

Given a square-integrable auxiliary variate $C$ simulated jointly with $Y = f(\mathbf{U})$ whose exact expectation $\theta = \mathbb{E}[C]$ is known analytically, define the linear control variate family $\hat{Y}_{\text{CV}}(\beta) = Y - \beta(C - \theta)$. Minimizing $\operatorname{Var}(Y - \beta(C - \theta)) = \operatorname{Var}(Y) - 2\beta \operatorname{Cov}(Y, C) + \beta^2 \operatorname{Var}(C)$ with respect to $\beta$ gives:

$$\beta^* = \frac{\operatorname{Cov}(Y, C)}{\operatorname{Var}(C)}, \qquad \operatorname{Var}(\hat{Y}_{\text{CV}}(\beta^*)) = (1 - \rho_{Y, C}^2) \operatorname{Var}(Y)$$

where $\rho_{Y,C}$ is the Pearson correlation between payoff and control. `ControlVariateEstimator` supports multivariate control vectors $\mathbf{C} \in \mathbb{R}^q$ via $\boldsymbol{\beta}^* = \Sigma_{\mathbf{C}}^{-1} \Sigma_{\mathbf{C}, Y}$.

### 2.5 Importance Sampling & Cross-Entropy Optimization (`CrossEntropyImportanceSampler`)

For rare-event expectations $I = \mathbb{E}_p[f(X)]$, change probability measure to a strictly positive proposal $q(x)$ on $\{x : f(x)p(x) \ne 0\}$:

$$I = \int f(x)\,\frac{p(x)}{q(x)}\,q(x)\,dx = \mathbb{E}_q\!\left[f(X)\,L(X)\right], \qquad L(x) = \frac{p(x)}{q(x)}$$

The **zero-variance importance density** is $q^*(x) = \frac{|f(x)|p(x)}{\int |f(t)|p(t)\,dt}$, which is intractable because its normalizing constant equals the unknown integral. Rubinstein's (1999) **Cross-Entropy (CE) Method** iteratively updates parametric family $q_\theta$ (`GaussianMixtureProposal`) to minimize Kullback–Leibler divergence $D_{\text{KL}}(q^* \| q_\theta)$:

$$\theta_{t+1} = \arg\max_{\theta} \sum_{i=1}^{N} \mathbf{1}_{\{S(X_i) \ge \gamma_t\}}\,\frac{p(X_i)}{q_{\theta_t}(X_i)} \ln q_\theta(X_i)$$

over elite quantiles $\gamma_t$, converging toward the variance-minimizing tail distribution.

---

## 3. Quasi-Monte Carlo & Discrepancy Theory (`quasiMonteCarlo.ts`)

### 3.1 Star Discrepancy & Koksma–Hlawka Inequality

Rather than randomizing points, QMC constructs deterministic point sets $P_N = \{\mathbf{u}_1, \dots, \mathbf{u}_N\} \subset [0, 1)^d$ minimizing **star discrepancy**:

$$D_N^*(P_N) = \sup_{\mathbf{x} \in (0, 1]^d} \left| \frac{1}{N}\sum_{i=1}^{N} \mathbf{1}_{[\mathbf{0}, \mathbf{x})}(\mathbf{u}_i) - \prod_{j=1}^{d} x_j \right|$$

and measures $L_2$ discrepancy (`l2Discrepancy`) in quadratic norm (`starDiscrepancy`).

**Theorem 3.4 (Koksma–Hlawka Inequality, 1961).** *If $f$ has bounded variation $V_{\text{HK}}(f) < \infty$ in the sense of Hardy and Krause on $[0, 1]^d$, then for any point set $P_N \subset [0, 1)^d$:*

$$\left| \frac{1}{N} \sum_{i=1}^{N} f(\mathbf{u}_i) - \int_{[0, 1)^d} f(\mathbf{u})\,d\mathbf{u} \right| \le V_{\text{HK}}(f)\, D_N^*(P_N)$$

Because low-discrepancy sequences achieve $D_N^*(P_N) = \mathcal{O}((\log N)^d / N)$ (Niederreiter, 1992), QMC asymptotically beats Monte Carlo's $\mathcal{O}(N^{-1/2})$ convergence rate by nearly a quadratic factor on smooth integrands.

### 3.2 Implemented Low-Discrepancy Constructions

1. **Sobol Sequences (`sobolGenerate`, `sobolStrategy`)**: Base-2 digital $(t, s)$-sequences constructed from primitive polynomials over $\mathbb{F}_2$ and Joe–Kuo direction numbers $v_{j,k} = m_{j,k} / 2^k$ (Sobol', 1967; Joe & Kuo, 2008). Using Antonov–Saleev Gray-code ordering ($\text{gray}(i) = i \oplus \lfloor i/2 \rfloor$), step $i+1$ updates coordinate $j$ via a single bitwise XOR with $v_{j, c}$ where $c$ is the rightmost zero bit of $i$, achieving $\mathcal{O}(1)$ generation per sample.
2. **Halton Sequences (`haltonGenerate`, `haltonStrategy`)**: Coordinate $j$ applies the van der Corput radical-inverse operator $\phi_{p_j}(i) = \sum_{k=0}^\infty d_k(i) p_j^{-(k+1)}$ using the $j$-th prime base $p_j$.
3. **Faure Sequences (`faureGenerate`, `faureStrategy`)**: Choose prime $p \ge d$; generate coordinates via binomial-coefficient Pascal upper-triangular matrices $C^j \pmod p$.
4. **Randomized QMC (`randomizedQmcStrategy`, Owen Scrambling)**: Applies random Cranley–Patterson modulo-1 shifts or Owen nested uniform scrambling (Owen, 1997). Scrambling restores exact unbiasedness ($\mathbb{E}[\hat{I}_{\text{RQMC}}] = I$), enables valid standard-error estimates across independent scramblings, and improves variance convergence for sufficiently smooth functions to $\mathcal{O}(N^{-3}(\log N)^{d-1})$ (RMSE $\mathcal{O}(N^{-3/2+\varepsilon})$).

---

## 4. Adaptive Sequential Sampling (`adaptiveSampling.ts`)

### 4.1 Sequential Probability Ratio Test (SPRT) Early Stopping

Instead of fixing $N$ blindly, `adaptiveSamplingStrategy` monitors running confidence half-width $\text{hw}_n = z_{\alpha/2} \frac{s_n}{\sqrt{n}}$ against relative/absolute tolerance $\epsilon$ and Wald's Sequential Probability Ratio Test (Wald, 1945) log-likelihood statistic:

$$\Lambda_n = \sum_{i=1}^{n} \ln \frac{p_1(Y_i)}{p_0(Y_i)}, \qquad B = \ln\frac{\beta}{1 - \alpha} < \Lambda_n < \ln\frac{1 - \beta}{\alpha} = A$$

terminating immediately once a boundary or precision threshold is met.

### 4.2 Multi-Fidelity Monte Carlo (MFMC)

Given an expensive high-fidelity model $f^{(0)}$ (cost $w_0$) and correlated low-fidelity surrogates $f^{(1)}, \dots, f^{(L)}$ (cost $w_\ell \ll w_0$), MFMC (Peherstorfer et al., 2016) constructs a telescoping control-variate estimator $\hat{\mu}_{\text{MF}} = \bar{f}^{(0)}_{m_0} + \sum_{\ell=1}^L \alpha_\ell (\bar{f}^{(\ell)}_{m_\ell} - \bar{f}^{(\ell)}_{m_{\ell-1}})$, balancing sample counts $m_\ell$ analytically from pairwise correlations $\rho_{0,\ell}$ and cost ratios $w_\ell / w_0$.

---

## References (APA 7th Edition)

- Glasserman, P. (2003). *Monte Carlo methods in financial engineering*. Springer. https://doi.org/10.1007/978-0-387-21617-1
- Hammersley, J. M., & Handscomb, D. C. (1964). *Monte Carlo methods*. Methuen. https://doi.org/10.1007/978-94-009-5819-7
- Joe, S., & Kuo, F. Y. (2008). Constructing Sobol sequences with better two-dimensional projections. *SIAM Journal on Scientific Computing*, *30*(5), 2635–2654. https://doi.org/10.1137/070709359
- McKay, M. D., Beckman, R. J., & Conover, W. J. (1979). A comparison of three methods for selecting values of input variables in the analysis of output from a computer code. *Technometrics*, *21*(2), 239–245. https://doi.org/10.1080/00401706.1979.10489755
- Neyman, J. (1934). On the two different aspects of the representative method: The method of stratified sampling and the method of purposive selection. *Journal of the Royal Statistical Society*, *97*(4), 558–625. https://doi.org/10.2307/2342192
- Niederreiter, H. (1992). *Random number generation and quasi-Monte Carlo methods*. Society for Industrial and Applied Mathematics. https://doi.org/10.1137/1.9781611970081
- Owen, A. B. (1997). Monte Carlo variance of scrambled net quadrature. *SIAM Journal on Numerical Analysis*, *34*(5), 1884–1910. https://doi.org/10.1137/S0036142994277468
- Peherstorfer, B., Willcox, K., & Gunzburger, M. (2016). Optimal model management for multifidelity Monte Carlo estimation. *SIAM Journal on Scientific Computing*, *38*(5), A3163–A3194. https://doi.org/10.1137/15M1046472
- Rubinstein, R. Y. (1999). The cross-entropy method for combinatorial and continuous optimization. *Methodology and Computing in Applied Probability*, *1*(2), 127–190. https://doi.org/10.1023/A:1010091220143
- Sobol', I. M. (1967). On the distribution of points in a cube and the approximate evaluation of integrals. *USSR Computational Mathematics and Mathematical Physics*, *7*(4), 86–112. https://doi.org/10.1016/0041-5553(67)90144-9
- Stein, M. (1987). Large sample properties of simulations using Latin hypercube sampling. *Technometrics*, *29*(2), 143–151. https://doi.org/10.1080/00401706.1987.10488205
- Wald, A. (1945). Sequential tests of statistical hypotheses. *The Annals of Mathematical Statistics*, *16*(2), 117–186. https://doi.org/10.1214/aoms/1177731118
