# Advanced Computational Methods (`@quanteon/core/advanced`)

The `packages/core/src/advanced/` module implements five cutting-edge quantitative research methods designed for high-dimensional stochastic modeling, non-parametric path analysis, operator learning, combinatorial optimization, and causal inference.

---

## 1. Spectral-Markovian Rough Volatility (`spectralRoughVol.ts`)

Classical Rough Bergomi (rBergomi) models with Hurst exponent $H \in (0, 0.5)$ exhibit singular Volterra kernels $K(t) = t^{H - 1/2}$, requiring $O(N^2)$ memory/compute per path.

### Mathematical Innovation: Laplace Spectral-Markovian Lift
Using the Laplace identity for $\alpha = \tfrac{1}{2} - H$:

$$t^{-\alpha} = \frac{1}{\Gamma(\alpha)} \int_0^\infty \lambda^{\alpha - 1} e^{-\lambda t}\, d\lambda \approx \sum_{m=1}^{M} w_m e^{-\lambda_m t}$$

discretized over a geometric frequency grid $\lambda_m \in [\lambda_{\min}, \lambda_{\max}]$, the non-Markovian Volterra integral is lifted into an $M$-dimensional Markovian Ornstein-Uhlenbeck system updated in $O(M \cdot N)$ time:

$$dY_m(t) = -\lambda_m Y_m(t)\,dt + dW_t, \qquad W_H(t) \approx \sqrt{2H_t} \sum_{m=1}^{M} w_m Y_m(t)$$

### Regime-Adaptive Hurst Exponent
`SpectralRoughVolatilityEngine` further introduces state-dependent roughness $H(v_t)$ that intensifies during market stress:

$$H(v_t) = H_{\min} + \frac{H_{\max} - H_{\min}}{1 + \exp\!\left(\kappa (v_t - \bar{v})\right)}$$

and estimates the empirical rough-volatility short-maturity ATM implied volatility skew power law $\psi(\tau) \propto \rho \eta \tau^{H - 1/2}$.

```mermaid
flowchart LR
    K["Singular Kernel t^(H-1/2)"] --> L["Laplace Quadrature (M=8..12 nodes)"]
    L --> OU["M-Dim Markovian OU Factors Y_m(t)"]
    OU --> H["Adaptive Hurst H(v_t)"]
    H --> V["Wick-Exponential Variance v_t"]
    V --> S["Exact Log-Spot S_t & ATM Skew"]
```

---

## 2. Path Signatures & Signature-Kernel MMD (`pathSignatures.ts`)

### Chen's Identity & Lead-Lag Realized Variation
For a path $X: [0, T] \to \mathbb{R}^d$, the truncated signature $S^{(M)}(X) = (1, S^{(1)}, S^{(2)}, \dots, S^{(M)})$ is computed incrementally via **Chen's Identity**:

$$S(X)_{0, t_{k+1}} = S(X)_{0, t_k} \otimes \exp(\Delta X_k)$$

Applying the **Lead-Lag transform** (`leadLagTransform`) lifts a 1D price series into $\mathbb{R}^2$ so that the level-2 signature directly encodes realized quadratic variation.

### Hall-Basis Log-Signature Compression & Sig-MMD
- **Log-Signature Compression**: Eliminates symmetric shuffle redundancy by extracting increments $S^{(1)}_i$ and antisymmetric **Lévy areas** $A_{ij} = \frac{1}{2}(S^{(2)}_{ij} - S^{(2)}_{ji})$.
- **Signature-Kernel MMD (`signatureMMD`)**: Non-parametric path-space distributional distance between two ensembles $\mathcal{A}, \mathcal{B}$:
  $$\operatorname{MMD}^2_{\text{sig}}(\mathcal{A}, \mathcal{B}) = \mathbb{E}[k_{\text{sig}}(X, X')] + \mathbb{E}[k_{\text{sig}}(Y, Y')] - 2\mathbb{E}[k_{\text{sig}}(X, Y)]$$
- **Linear-on-Signature Derivative Pricer (`SignaturePayoffPricer`)**: Exploits the universal approximation theorem on path space to price path-dependent payoffs (e.g., Asian options) as $\hat{f}(X) = \langle \theta, S^{(M)}(\operatorname{LeadLag}(X)) \rangle$ via ridge regression.

---

## 3. Spectral Fourier Neural Operator & Martingale Neural SDE (`fourierNeuralSde.ts`)

### 1D Spectral Fourier Neural Operator (`FourierNeuralOperator1D`)
Maps input functions $u(x)$ (e.g., volatility curves or payoffs) to output functions $v(x)$ across **arbitrary grid resolutions** (zero-shot super-resolution):

$$v(x) = \operatorname{GELU}\!\left( W u(x) + \mathcal{F}^{-1}\!\left( R_\theta \cdot \mathcal{F}(u) \right)(x) + b \right)$$

where $\mathcal{F}$ (`dft1D`) retains the lowest $K$ Fourier modes, $R_\theta \in \mathbb{C}^K$ applies complex spectral convolution, and $\mathcal{F}^{-1}$ (`idft1D`) reconstructs on any target resolution $N_{\text{out}}$.

### Martingale-Constrained Neural SDE (`MartingaleNeuralSDE`)
Parameterizes state-dependent neural local volatility $\sigma_\phi(t, \ln(S_t / S_0))$ and applies an exact risk-neutral martingale projection layer:

$$\tilde{S}_T^{(p)} = S_T^{(p)} \cdot \frac{S_0}{\frac{1}{P}\sum_{q=1}^P e^{-rT} S_T^{(q)}}$$

guaranteeing no-arbitrage $\mathbb{E}^{\mathbb{Q}}[e^{-rT}\tilde{S}_T] = S_0$ to machine precision ($< 10^{-10}$).

---

## 4. Quantum-Inspired Solvers & Tensor Networks (`tensorAnnealing.ts`)

### Path-Integral Simulated Quantum Annealing (`solveQUBOSimulatedQuantumAnnealing`)
Solves NP-hard discrete cardinality-constrained portfolio QUBO problems:

$$\min_{z \in \{0,1\}^n} z^T Q z + c^T z + P_{\text{card}}\left(\sum_{i=1}^n z_i - K\right)^2$$

by simulating $P$ Trotter-Suzuki quantum replicas coupled by a decaying transverse tunneling field $\Gamma(t)$ with inter-replica ferromagnetic coupling:

$$J_\perp(t) = -\frac{1}{2\beta} \ln \tanh\!\left(\frac{\beta \Gamma(t)}{P}\right)$$

enabling quantum tunneling through narrow energy barriers where classical simulated annealing stalls.

### Chebyshev Amplitude Estimation & MPS Tensor-Train
- **`quantumAmplitudeEstimate`**: Clenshaw-Curtis / Chebyshev spectral quadrature over amplitude angles $\theta_k = \frac{k\pi}{N}$ achieving near-quadratic convergence on smooth payoffs.
- **`contractMPSExpectation`**: Contracts Matrix Product State (Tensor-Train) rank-$r$ cores $G_1 \cdots G_d$ in $O(d \cdot r^2)$ instead of $O(n^d)$.

---

## 5. Causal Inference for Finance (`causalDiscovery.ts`)

```mermaid
flowchart LR
    DATA[Observational Factor & Asset Panel] --> DML["Double / Debiased ML (K-Fold Orthogonal Residuals)"]
    DATA --> NOTEARS["NOTEARS Continuous DAG Discovery h(W)=tr(exp(W∘W))-d=0"]
    NOTEARS --> DO["Pearl do(X_k = x*) Graph Mutilation"]
    DO --> CF[Counterfactual Portfolio Stress-Test Deltas]
```

- **Double / Debiased Machine Learning (`estimateCausalEffectDML`)**: Cross-fits outcome nuisance $\hat{g}(X)$ and treatment nuisance $\hat{m}(X)$ to compute the Neyman-orthogonal causal alpha estimator:
  $$\hat{\theta}_{\text{DML}} = \frac{\sum_i \tilde{T}_i \tilde{Y}_i}{\sum_i \tilde{T}_i^2}, \qquad \tilde{Y}_i = Y_i - \hat{g}(X_i), \quad \tilde{T}_i = T_i - \hat{m}(X_i)$$
- **NOTEARS Continuous DAG Learning (`discoverCausalDAG`)**: Solves the continuous smooth acyclicity program via Augmented Lagrangian + proximal $L_1$ soft-thresholding:
  $$\min_W \frac{1}{2n}\|X - XW\|_F^2 + \lambda \|W\|_1 \quad \text{s.t.} \quad h(W) = \operatorname{tr}\!\left(e^{W \circ W}\right) - d = 0$$
- **Pearl `do`-Calculus Stress-Testing (`runStructuralCounterfactual`)**: Cuts all incoming causal edges to the intervened node $k$, fixes $X_k = x^*$, and solves $(I - W_{\text{mutilated}}^T) X^* = \mu_{\text{intervened}}$ to propagate structural macro shocks.
