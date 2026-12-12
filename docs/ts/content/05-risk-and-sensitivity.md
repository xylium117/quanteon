# Chapter 5 — Coherent Tail Risk, Extreme Value Theory & Global Sensitivity

This chapter presents the mathematical foundations and computational algorithms implemented in `packages/core/src/risk/` (`var.ts`, `cvar.ts`, `tail.ts`, `scenarios.ts`) and `packages/core/src/sensitivity/` (`index.ts`, `oat.ts`, `correlation.ts`, `sobol.ts`, `tornado.ts`).

---

## 1. Axiomatic Risk Measurement (`src/risk/`)

### 1.1 Outcome vs. Loss Sign Convention

Let $Y \in L^1(\Omega, \mathcal{F}, \mathbb{P})$ denote a simulated portfolio outcome (profit/loss) and $L = -Y$ denote the corresponding financial loss. All risk measures in `@quanteon/core/risk` state their sign convention explicitly:

- **Lower-tail outcome risk** (used in browser analytics for arbitrary simulated outputs): inspects the left quantile $Q_{1-\alpha}(Y)$ at confidence level $\alpha \in (0, 1)$.
- **Upper-tail loss risk** (standard financial convention in `var.ts`, `cvar.ts`): inspects $\operatorname{VaR}_\alpha(L) = \inf\{ l \in \mathbb{R} : \mathbb{P}(L \le l) \ge \alpha \}$.

### 1.2 Artzner's Coherent Risk Axioms & CVaR / Expected Shortfall

Let $\rho: \mathcal{X} \to \mathbb{R}$ map a risk position $X$ (payoff convention: larger $X$ is preferable) to a required capital buffer. Artzner, Delbaen, Eber, and Heath (1999) define $\rho$ as **coherent** if it satisfies four axioms for all $X, Y \in \mathcal{X}$, $c \in \mathbb{R}$, and $\lambda \ge 0$:

1. **Monotonicity**: If $X \le Y$ almost surely, then $\rho(X) \ge \rho(Y)$.
2. **Translation Invariance**: $\rho(X + c) = \rho(X) - c$.
3. **Positive Homogeneity**: $\rho(\lambda X) = \lambda \rho(X)$.
4. **Subadditivity**: $\rho(X + Y) \le \rho(X) + \rho(Y)$ *(diversification never increases risk)*.

**Theorem 5.1 (Incoherence of VaR vs. Coherence of CVaR).** *Value-at-Risk fails subadditivity in general (for example, portfolios of independent defaultable bonds or asymmetric jump payoffs), whereas Conditional Value-at-Risk (Expected Shortfall), defined by Acerbi and Tasche (2002) as:*

$$\operatorname{CVaR}_\alpha(X) = -\frac{1}{1-\alpha} \int_0^{1-\alpha} F_X^{-1}(u)\,du = \frac{1}{1-\alpha}\int_\alpha^1 \operatorname{VaR}_p(L)\,dp$$

*(which reduces to $\mathbb{E}[L \mid L \ge \operatorname{VaR}_\alpha(L)]$ for continuous loss distributions) satisfies all four Artzner axioms and is convex in portfolio weights.*

`var.ts` provides Historical order-statistic VaR, Parametric Gaussian/Cornish–Fisher VaR, and Bootstrap percentile confidence intervals. `cvar.ts` evaluates empirical tail expectations and tail-to-VaR excess ratios.

---

## 2. Extreme Value Theory (`src/risk/tail.ts`)

Empirical quantiles fail when extrapolation beyond the maximum observed sample is needed (e.g., $\alpha = 0.999$). Extreme Value Theory (EVT) provides parametric asymptotic laws for extreme tail excesses.

### 2.1 Pickands–Balkema–de Haan Theorem & Generalized Pareto Distribution (GPD)

Let $u$ be a high threshold and $Y = L - u \mid L > u$ denote exceedances over $u$. Define the conditional excess distribution function $F_u(y) = \mathbb{P}(L - u \le y \mid L > u)$.

**Theorem 5.2 (Pickands–Balkema–de Haan, 1974/1975).** *For a broad class of underlying distributions (all domains of attraction of extreme-value laws), there exists a positive scaling function $\beta(u)$ such that as threshold $u$ approaches the right endpoint $x_F$:*

$$\lim_{u \to x_F} \sup_{0 \le y < x_F - u} \left| F_u(y) - G_{\xi, \beta(u)}(y) \right| = 0$$

*where $G_{\xi, \beta}$ is the **Generalized Pareto Distribution (GPD)**:*

$$G_{\xi, \beta}(y) = \begin{cases} 1 - \left(1 + \dfrac{\xi y}{\beta}\right)^{-1/\xi}, & \xi \ne 0 \\ 1 - \exp\!\left(-\dfrac{y}{\beta}\right), & \xi = 0 \end{cases}$$

Shape parameter $\xi$ determines tail behavior: $\xi > 0$ (Fréchet heavy power-law tail), $\xi = 0$ (Gumbel light exponential tail), and $\xi < 0$ (Weibull finite-endpoint tail). Closed-form POT tail risk estimates follow directly:

$$\widehat{\operatorname{VaR}}_p = u + \frac{\hat{\beta}}{\hat{\xi}}\left[\left(\frac{n}{N_u}(1 - p)\right)^{-\hat{\xi}} - 1\right], \qquad \widehat{\operatorname{CVaR}}_p = \frac{\widehat{\operatorname{VaR}}_p}{1 - \hat{\xi}} + \frac{\hat{\beta} - \hat{\xi} u}{1 - \hat{\xi}} \quad (\hat{\xi} < 1)$$

### 2.2 Hill Tail-Index Estimator (`tail.ts`)

For heavy-tailed losses ($\xi = 1/\alpha_{\text{tail}} > 0$) sorted as order statistics $L_{(1)} \ge L_{(2)} \ge \dots \ge L_{(n)}$, Hill's (1975) conditional maximum-likelihood estimator over the upper $k$ order statistics is:

$$\hat{\xi}_{\text{Hill}}(k) = \frac{1}{k} \sum_{i=1}^{k} \ln\!\left(\frac{L_{(i)}}{L_{(k+1)}}\right)$$

which is asymptotically normal $\sqrt{k}(\hat{\xi}_{\text{Hill}} - \xi) \xrightarrow{d} \mathcal{N}(0, \xi^2)$ under second-order regular variation conditions.

---

## 3. Global & Local Sensitivity Analysis (`src/sensitivity/`)

```mermaid
flowchart TB
    MOD["ExperimentModel (Parameters, Variables, Expressions)"] --> OAT["CRN OAT Perturbation\nE[f(X ± delta_j)] with shared draws"]
    MOD --> CORR["Joint MC Sampling\nPearson r, Spearman rho, Kendall tau, Partial"]
    MOD --> SOBOL["Saltelli / Sobol Global ANOVA\nFirst-Order S_i & Total-Effect S_Ti"]
    OAT --> TORN["Tornado Ranking & Low/High Deltas"]
    CORR & OAT --> VSHARE["Normalized Variance Share r_j^2 / sum r_k^2"]
```

### 3.1 Common Random Numbers (CRN) Expectation OAT (`sensitivity/index.ts`)

Single-point perturbation at the distribution mean $\mu_j$ produces zero sensitivity whenever $f$ is piecewise constant near $\mu$ (e.g., indicator functions $\mathbf{1}_{\{x^2 + y^2 \le 1\}}$ in Monte Carlo $\pi$ estimation or deep out-of-the-money digital options). Instead, `SensitivityAnalyzer.runOAT` draws a shared Monte Carlo ensemble $\{\mathbf{X}^{(i)}\}_{i=1}^N$ and evaluates **Common Random Numbers (CRN) expected output deltas**:

$$\hat{\Delta}_j^+ = \frac{1}{N}\sum_{i=1}^{N}\Big[f(\mathbf{X}^{(i)} + \delta_j \mathbf{e}_j) - f(\mathbf{X}^{(i)})\Big], \qquad \hat{\Delta}_j^- = \frac{1}{N}\sum_{i=1}^{N}\Big[f(\mathbf{X}^{(i)} - \delta_j \mathbf{e}_j) - f(\mathbf{X}^{(i)})\Big]$$

Because paired evaluations reuse the exact same random draws $\mathbf{X}^{(i)}$, estimator variance $\operatorname{Var}(\hat{\Delta}_j^\pm)$ shrinks dramatically via positive correlation between base and shocked evaluations while faithfully propagating threshold crossings across the distribution.

### 3.2 Correlation Measures (`correlation.ts`)

Given paired joint samples $(X_i, Y_i)_{i=1}^N$:
- **Pearson Linear Correlation**: $r_{X,Y} = \frac{\sum (X_i - \bar{X})(Y_i - \bar{Y})}{\sqrt{\sum (X_i - \bar{X})^2 \sum (Y_i - \bar{Y})^2}} \in [-1, 1]$.
- **Spearman Rank Correlation**: $\rho_{X,Y} = r_{\operatorname{rank}(X), \operatorname{rank}(Y)}$, invariant under all strictly monotone transformations (detecting nonlinear curvature when $|\rho| > |r|$).
- **Kendall's $\tau$**: Rank concordance $\tau = \frac{N_c - N_d}{\binom{N}{2}}$ comparing concordant vs. discordant pairs.
- **Partial Correlation**: Measures direct linear association between $X_j$ and $Y$ after projecting out linear effects of confounding covariates $\mathbf{Z}$ via matrix inversion of the correlation matrix or residual regression.

### 3.3 Hoeffding–Sobol Variance Decomposition (`sobol.ts`)

**Theorem 5.3 (Sobol–Hoeffding ANOVA Representation, 1993).** *Let $f \in L^2([0, 1]^d)$ with mutually independent inputs $U_1, \dots, U_d$. Then $f$ admits a unique orthogonal functional decomposition:*

$$f(\mathbf{u}) = f_0 + \sum_{i=1}^{d} f_i(u_i) + \sum_{1 \le i < j \le d} f_{ij}(u_i, u_j) + \dots + f_{1\dots d}(u_1, \dots, u_d)$$

*where $\int_0^1 f_{i_1 \dots i_s}\,du_{i_k} = 0$ for every $k \in \{1, \dots, s\}$. Squaring and integrating yields orthogonal variance decomposition:*

$$D = \operatorname{Var}(f(\mathbf{U})) = \sum_{s=1}^{d} \sum_{1 \le i_1 < \dots < i_s \le d} D_{i_1 \dots i_s}$$

The **first-order Sobol index** $S_i$ and **total-effect index** $S_{Ti}$ (Homma & Saltelli, 1996) are:

$$S_i = \frac{\operatorname{Var}(\mathbb{E}[Y \mid U_i])}{\operatorname{Var}(Y)} = \frac{D_i}{D}, \qquad S_{Ti} = \frac{\mathbb{E}[\operatorname{Var}(Y \mid \mathbf{U}_{\sim i})]}{\operatorname{Var}(Y)} = 1 - \frac{\operatorname{Var}(\mathbb{E}[Y \mid \mathbf{U}_{\sim i}])}{\operatorname{Var}(Y)}$$

`sobol.ts` implements the **Saltelli (2002) matrix-resampling estimator** using two independent input matrices $A, B \in \mathbb{R}^{N \times d}$ and cross-matrices $A_B^{(i)}$ (all columns from $A$ except column $i$ from $B$) requiring $N(d + 2)$ model evaluations instead of $N^2$. Note that `runSensitivityAnalysis` returns normalized squared-correlation variance shares $V_j = r_j^2 / \sum_k r_k^2$ (falling back to squared OAT swing for deterministic-only models) in $[0, 1]$ alongside Tornado rankings and Sobol indices.

---

## References (APA 7th Edition)

- Acerbi, C., & Tasche, D. (2002). On the coherence of expected shortfall. *Journal of Banking & Finance*, *26*(7), 1487–1503. https://doi.org/10.1016/S0378-4266(02)00283-2
- Artzner, P., Delbaen, F., Eber, J.-M., & Heath, D. (1999). Coherent measures of risk. *Mathematical Finance*, *9*(3), 203–228. https://doi.org/10.1111/1467-9965.00068
- Balkema, A. A., & de Haan, L. (1974). Residual life time at great age. *The Annals of Probability*, *2*(5), 792–804. https://doi.org/10.1214/aop/1176996548
- Hill, B. M. (1975). A simple general approach to inference about the tail of a distribution. *The Annals of Statistics*, *3*(5), 1163–1174. https://doi.org/10.1214/aos/1176343247
- Homma, T., & Saltelli, A. (1996). Importance measures in global sensitivity analysis of nonlinear models. *Reliability Engineering & System Safety*, *52*(1), 1–17. https://doi.org/10.1016/0951-8320(96)00002-6
- Pickands, J., III. (1975). Statistical inference using extreme order statistics. *The Annals of Statistics*, *3*(1), 119–131. https://doi.org/10.1214/aos/1176343003
- Saltelli, A. (2002). Making best use of model evaluations to compute sensitivity indices. *Computer Physics Communications*, *145*(2), 280–297. https://doi.org/10.1016/S0010-4655(02)00280-1
- Sobol', I. M. (1993). Sensitivity estimates for nonlinear mathematical models. *Mathematical Modelling and Computational Experiments*, *1*(4), 407–414.
