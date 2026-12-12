# Chapter 7 — Frontier Quantitative Research Methods (`@quanteon/core/advanced`)

`packages/core/src/advanced/` implements five advanced computational paradigms bridging fractional stochastic calculus, rough path geometry, operator learning, quantum-inspired statistical mechanics, and causal discovery.

---

## 1. Spectral-Markovian Rough Volatility (`spectralRoughVol.ts`)

Empirical equity variance exhibits roughness well below standard Brownian motion ($H = 0.5$), matching Hurst exponents $H \approx 0.1$ (Gatheral et al., 2018). In the **Rough Bergomi (rBergomi)** model (Bayer et al., 2016), instantaneous variance satisfies:

$$v_t = \xi_0(t) \exp\!\left(\eta \int_0^t K_H(t - s)\,dW_s - \frac{1}{2}\eta^2 \int_0^t K_H(t - s)^2\,ds\right), \qquad K_H(u) = \sqrt{2H}\, u^{H - 1/2}$$

Because $K_H(t - s)$ is singular at $t = s$ and non-Markovian, exact Cholesky/Volterra simulation requires $\mathcal{O}(N^2)$ work per path over $N$ time steps.

### 1.1 Mathematical Derivation: Laplace Spectral-Markovian Lift

Setting $\alpha = \frac{1}{2} - H \in (0, \frac{1}{2})$, apply the completely monotone Laplace integral identity (Abi Jaber & El Euch, 2019):

$$u^{-\alpha} = \frac{1}{\Gamma(\alpha)} \int_0^{\infty} \lambda^{\alpha - 1} e^{-\lambda u}\,d\lambda \approx \sum_{m=1}^{M} w_m e^{-\lambda_m u}$$

Discretizing over a geometric frequency quadrature grid $\lambda_m \in [\lambda_{\min}, \lambda_{\max}]$ substitutes the singular memory kernel with $M$ Markovian Ornstein–Uhlenbeck factors $Y_m(t)$:

$$dY_m(t) = -\lambda_m Y_m(t)\,dt + dW_t, \qquad \int_0^t (t - s)^{-\alpha}\,dW_s \approx \sum_{m=1}^{M} w_m Y_m(t)$$

Exact exponential-Euler stepping for each OU factor reduces per-path complexity from $\mathcal{O}(N^2)$ to $\mathcal{O}(M \cdot N)$ with $M \approx 8\text{--}12$ lift nodes.

### 1.2 Regime-Adaptive Hurst Exponent (`SpectralRoughVolatilityEngine`)

To capture empirical roughening during market volatility spikes, `SpectralRoughVolatilityEngine` parameterizes state-dependent roughness:

$$H(v_t) = H_{\min} + \frac{H_{\max} - H_{\min}}{1 + \exp\!\left(\kappa(v_t - \bar{v})\right)}$$

and reproduces the short-maturity ATM implied volatility skew power-law decay $\psi(\tau) = \left|\frac{\partial \sigma_{\text{imp}}}{\partial k}\right|_{k=0} \propto \rho \eta \tau^{H - 1/2}$.

```mermaid
flowchart LR
    K["Singular Kernel t^(H - 1/2)"] --> LQ["Laplace Quadrature\nM = 8..12 geometric nodes"]
    LQ --> OU["M-Dim Markovian OU Factors\ndY_m = -lambda_m Y_m dt + dW_t\nO(M * N) complexity"]
    OU --> AH["Regime-Adaptive Hurst H(v_t)"]
    AH --> WT["Wick-Exponential Variance v_t"]
    WT --> ST["Log-Spot S_t & Short-Maturity ATM Skew"]
```

---

## 2. Path Signatures & Signature-Kernel MMD (`pathSignatures.ts`)

### 2.1 Tensor Algebra & Chen's Identity

Following Terry Lyons's (1998) rough path theory, let $X: [0, T] \to \mathbb{R}^d$ be a bounded-variation path. Its **truncated signature** of depth $M$ lies in the tensor algebra $T^{(M)}(\mathbb{R}^d) = \bigoplus_{k=0}^M (\mathbb{R}^d)^{\otimes k}$, whose $k$-th level terms are iterated integrals:

$$S(X)_{0, T}^{(k),\, i_1 \dots i_k} = \int_{0 < t_1 < \dots < t_k < T} dX_{t_1}^{(i_1)} \cdots dX_{t_k}^{(i_k)}$$

**Theorem 7.1 (Chen's Identity).** *For any intermediate time $u \in [s, t]$, the signature factorizes multiplicatively in the tensor algebra:*

$$S(X)_{s, t} = S(X)_{s, u} \otimes S(X)_{u, t}$$

For piecewise-linear discrete increments $\Delta X_k = X_{t_{k+1}} - X_{t_k}$, the segment signature equals the tensor exponential $\exp_{\otimes}(\Delta X_k) = \sum_{m=0}^M \frac{(\Delta X_k)^{\otimes m}}{m!}$, allowing single-pass streaming updates.

### 2.2 Lead–Lag Transform, Hall Log-Signature & Signature-Kernel MMD

- **Lead–Lag Transform (`leadLagTransform`)**: Embeds a scalar price series $(S_0, \dots, S_n)$ into $\mathbb{R}^2$ via staggered lead $(S^{\text{lead}})$ and lag $(S^{\text{lag}})$ coordinates; the antisymmetric **Lévy area** $A = \frac{1}{2}(S^{(2)}_{1,2} - S^{(2)}_{2,1})$ equals exact realized quadratic variation $\sum (\Delta S_k)^2$.
- **Log-Signature Compression**: Taking $\log_{\otimes}(S(X))$ removes redundant shuffle-product polynomials, mapping signatures into a minimal Lie-algebra Hall basis.
- **Signature-Kernel MMD (`signatureMMD`)**: Non-parametric hypothesis test comparing two path ensembles $\mathcal{A}, \mathcal{B}$ (Gretton et al., 2012):
  $$\operatorname{MMD}^2_{\text{sig}}(\mathcal{A}, \mathcal{B}) = \mathbb{E}[k_{\text{sig}}(X, X')] + \mathbb{E}[k_{\text{sig}}(Y, Y')] - 2\mathbb{E}[k_{\text{sig}}(X, Y)]$$
- **Universal Payoff Pricer (`SignaturePayoffPricer`)**: Exploits the Stone–Weierstrass universal approximation property of linear functionals on signatures ($\hat{f}(X) = \langle \boldsymbol{\theta}, S^{(M)}(\operatorname{LeadLag}(X)) \rangle$) fitted via $L_2$ ridge regression for path-dependent options.

---

## 3. Spectral Fourier Neural Operator & Martingale Neural SDE (`fourierNeuralSde.ts`)

### 3.1 1D Spectral Fourier Neural Operator (`FourierNeuralOperator1D`)

Rather than learning finite-dimensional point vectors, **Fourier Neural Operators (FNO)** (Li et al., 2021) learn resolution-invariant mappings between infinite-dimensional function spaces via convolution in Fourier frequency space:

$$v^{(\ell+1)}(x) = \operatorname{GELU}\!\left(W_\ell v^{(\ell)}(x) + \mathcal{F}^{-1}\!\left(R_\theta^{(\ell)} \cdot \mathcal{F}\!\big(v^{(\ell)}\big)\right)(x) + b_\ell\right)$$

Implemented purely in TypeScript via exact discrete Fourier transforms (`dft1D` / `idft1D`), keeping the lowest $K$ frequency modes and applying complex spectral weights $R_\theta \in \mathbb{C}^K$. Evaluation on a finer grid yields **zero-shot super-resolution** without retraining.

### 3.2 Martingale-Constrained Neural SDE (`MartingaleNeuralSDE`)

Parameterizes state-dependent local volatility $\sigma_\phi(t, \ln(S_t/S_0))$ via neural layers and enforces the exact **Fundamental Theorem of Asset Pricing no-arbitrage martingale constraint** ($\mathbb{E}^{\mathbb{Q}}[e^{-rT} S_T] = S_0$) across every simulated path ensemble via multiplicative Radon–Nikodym drift projection:

$$\tilde{S}_T^{(p)} = S_T^{(p)} \cdot \frac{S_0}{\frac{1}{P}\sum_{q=1}^{P} e^{-rT} S_T^{(q)}}$$

---

## 4. Quantum-Inspired Solvers & Tensor Networks (`tensorAnnealing.ts`)

### 4.1 Path-Integral Simulated Quantum Annealing (`solveQUBOSimulatedQuantumAnnealing`)

Cardinality-constrained portfolio selection forms an NP-hard Quadratic Unconstrained Binary Optimization (QUBO) problem over $\mathbf{z} \in \{0, 1\}^n$:

$$\min_{\mathbf{z} \in \{0, 1\}^n} H_C(\mathbf{z}) = \mathbf{z}^\top Q \mathbf{z} + \mathbf{c}^\top \mathbf{z} + P_{\text{card}}\left(\sum_{i=1}^{n} z_i - K\right)^2$$

Mapping binary bits to Ising spins $\sigma_i^z = 2z_i - 1 \in \{-1, +1\}$ under a transverse-field Ising Hamiltonian $\hat{H}(t) = H_C + \Gamma(t) \sum_{i=1}^n \hat{\sigma}_i^x$, the **Suzuki–Trotter decomposition** (Santoro et al., 2002) maps the $d$-dimensional quantum system at inverse temperature $\beta$ into a $(d+1)$-dimensional classical Ising system of $P$ coupled replicas with transverse ferromagnetic coupling:

$$J_\perp(t) = -\frac{1}{2\beta} \ln \tanh\!\left(\frac{\beta \Gamma(t)}{P}\right) > 0$$

As transverse field $\Gamma(t)$ decays monotonically to $0$, quantum tunneling through tall, narrow energy barriers enables escaping local minima where classical thermal simulated annealing freezes.

### 4.2 Chebyshev Spectral Amplitude Estimation & MPS Tensor-Train

- **Deterministic Quantum-Inspired Amplitude Estimation (`quantumAmplitudeEstimate`)**: Evaluates integrals on $[0, 1]$ using Chebyshev / Clenshaw–Curtis spectral quadrature at angles $\theta_k = \frac{k\pi}{N}$, achieving $\mathcal{O}(N^{-2})$ to exponential convergence on smooth functions (mirroring quadratic quantum speedup without quantum hardware).
- **Matrix Product State (`contractMPSExpectation`)**: Represents high-dimensional tensors $T_{i_1 \dots i_d}$ as products of rank-$r$ tensor-train cores $G_1[i_1] \cdots G_d[i_d]$ (Oseledets, 2011), reducing contraction complexity from exponential $\mathcal{O}(n^d)$ to linear-in-dimension $\mathcal{O}(d \cdot r^2)$.

---

## 5. Causal Inference & Continuous DAG Discovery (`causalDiscovery.ts`)

```mermaid
flowchart LR
    OBS["Observational Factor & Asset Panel"] --> DML["Double / Debiased ML\nK-Fold Cross-Fitted Orthogonal Residuals"]
    OBS --> NT["NOTEARS Continuous DAG Program\nh(W) = tr(exp(W o W)) - d = 0"]
    NT --> DO["Pearl Graph Mutilation\ndo(X_k = x*)"]
    DO --> CF["Counterfactual Propagation\n(I - W_mutilated^T) X* = mu_intervened"]
```

### 5.1 Double / Debiased Machine Learning (`estimateCausalEffectDML`)

Standard naive regression of asset return $Y$ on treatment $T$ suffers confounding bias from covariates $X$. Using K-fold cross-fitting to avoid overfitting bias, Chernozhukov et al. (2018) construct **Neyman-orthogonal residuals** $\tilde{Y}_i = Y_i - \hat{g}(X_i)$ and $\tilde{T}_i = T_i - \hat{m}(X_i)$, yielding a $\sqrt{N}$-consistent, asymptotically unbiased causal estimator:

$$\hat{\theta}_{\text{DML}} = \frac{\sum_{i=1}^{n} \tilde{T}_i \tilde{Y}_i}{\sum_{i=1}^{n} \tilde{T}_i^2}$$

### 5.2 NOTEARS Continuous Acyclicity Discovery (`discoverCausalDAG`)

Learning a Directed Acyclic Graph (DAG) adjacency matrix $W \in \mathbb{R}^{d \times d}$ from observational data is classically combinatorial. Zheng et al. (2018) proved that $W$ is acyclic if and only if:

$$h(W) = \operatorname{tr}\!\left(e^{W \circ W}\right) - d = 0$$

where $\circ$ is the Hadamard elementwise product. `discoverCausalDAG` minimizes the sparse structural equation loss $\frac{1}{2n}\|X - XW\|_F^2 + \lambda\|W\|_1$ subject to $h(W) = 0$ via Augmented Lagrangian updates and proximal $L_1$ soft-thresholding.

### 5.3 Pearl `do`-Calculus Structural Counterfactuals (`runStructuralCounterfactual`)

Under Pearl's (2009) Structural Causal Model $\mathbf{X} = W^\top \mathbf{X} + \boldsymbol{\varepsilon}$ (assuming causal sufficiency and faithfulness), an intervention $\operatorname{do}(X_k = x^*)$ severs all incoming edges into node $k$ (zeroing column $k$ of $W$ to form $W_{\text{mut}}$), solving the linear equilibrium system $(I - W_{\text{mut}}^\top)\mathbf{X}^* = \boldsymbol{\mu}_{\text{intervened}}$ to isolate true interventional shock propagation rather than passive conditional correlation.

---

## References (APA 7th Edition)

- Abi Jaber, E., & El Euch, O. (2019). Multifactor approximation of rough volatility models. *SIAM Journal on Financial Mathematics*, *10*(2), 309–349. https://doi.org/10.1137/18M1170236
- Bayer, C., Friz, P., & Gatheral, J. (2016). Pricing under rough volatility. *Quantitative Finance*, *16*(6), 887–904. https://doi.org/10.1080/14697688.2015.1099717
- Chernozhukov, V., Chetverikov, D., Demirer, M., Duflo, E., Hansen, C., Newey, W., & Robins, J. (2018). Double/debiased machine learning for treatment and structural parameters. *The Econometrics Journal*, *21*(1), C1–C68. https://doi.org/10.1111/ectj.12097
- Gatheral, J., Jaisson, T., & Rosenbaum, M. (2018). Volatility is rough. *Quantitative Finance*, *18*(6), 933–949. https://doi.org/10.1080/14697688.2017.1393551
- Gretton, A., Borgwardt, K. M., Rasch, M. J., Schölkopf, B., & Smola, A. (2012). A kernel two-sample test. *Journal of Machine Learning Research*, *13*(25), 723–773.
- Li, Z., Kovachki, N., Azizzadenesheli, K., Liu, B., Bhattacharya, K., Stuart, A., & Anandkumar, A. (2021). Fourier neural operator for parametric partial differential equations. In *International Conference on Learning Representations (ICLR)*. https://arxiv.org/abs/2010.08895
- Lyons, T. J. (1998). Differential equations driven by rough signals. *Revista Matemática Iberoamericana*, *14*(2), 215–310. https://doi.org/10.4171/RMI/240
- Oseledets, I. V. (2011). Tensor-train decomposition. *SIAM Journal on Scientific Computing*, *33*(5), 2295–2317. https://doi.org/10.1137/090752286
- Pearl, J. (2009). *Causality: Models, reasoning, and inference* (2nd ed.). Cambridge University Press. https://doi.org/10.1017/CBO9780511803161
- Santoro, G. E., Martoňák, R., Tosatti, E., & Car, R. (2002). Theory of quantum annealing of an Ising spin glass. *Science*, *295*(5564), 2427–2430. https://doi.org/10.1126/science.1068774
- Zheng, X., Aragam, B., Ravikumar, P. K., & Xing, E. P. (2018). DAGs with NO TEARS: Continuous optimization for structure learning. *Advances in Neural Information Processing Systems*, *31*, 9472–9483.
