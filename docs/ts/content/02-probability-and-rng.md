# Chapter 2 — Probability Foundations, PRNG Theory, Distributions & Online Statistics

This chapter develops the mathematical foundations underlying `@quanteon/core/random`, `@quanteon/core/distributions`, and `@quanteon/core/statistics`. Every implemented distribution, special function, random number generator, and online moment estimator is derived from first principles and mapped directly to its TypeScript realization.

---

## 1. Measure-Theoretic Probability Foundations

Let $(\Omega, \mathcal{F}, \mathbb{P})$ denote a **probability space**, where $\Omega$ is a sample space, $\mathcal{F} \subseteq 2^\Omega$ is a $\sigma$-algebra of measurable events, and $\mathbb{P}: \mathcal{F} \to [0, 1]$ is a probability measure satisfying Kolmogorov's axioms (Kolmogorov, 1933/1956):

1. **Non-negativity**: $\mathbb{P}(A) \ge 0$ for all $A \in \mathcal{F}$.
2. **Normalization**: $\mathbb{P}(\Omega) = 1$.
3. **Countable Additivity**: For any pairwise disjoint sequence $\{A_n\}_{n=1}^\infty \subset \mathcal{F}$, $\mathbb{P}\!\left(\bigcup_{n=1}^\infty A_n\right) = \sum_{n=1}^\infty \mathbb{P}(A_n)$.

A real-valued **random variable** is an $\mathcal{F}$-measurable function $X: \Omega \to \mathbb{R}$. Its **cumulative distribution function (CDF)** is $F_X(x) = \mathbb{P}(X \le x)$, which is non-decreasing, right-continuous with left limits (càdlàg), and satisfies $\lim_{x \to -\infty} F_X(x) = 0$ and $\lim_{x \to +\infty} F_X(x) = 1$.

- **Absolutely Continuous Case**: There exists a non-negative Borel-measurable **probability density function (PDF)** $f_X$ such that $F_X(x) = \int_{-\infty}^x f_X(t)\,dt$ and $\int_{-\infty}^\infty f_X(t)\,dt = 1$.
- **Discrete Case**: There exists a countable support $\mathcal{S} \subset \mathbb{R}$ and **probability mass function (PMF)** $p_X(k) = \mathbb{P}(X = k)$ with $\sum_{k \in \mathcal{S}} p_X(k) = 1$.

The **generalized inverse (quantile function)** is defined for $u \in (0, 1)$ by:

$$F_X^{-1}(u) = \inf \{ x \in \mathbb{R} : F_X(x) \ge u \}$$

**Theorem 2.1 (Probability Integral Transform / Inverse-Transform Sampling).** *If $U \sim \mathcal{U}(0, 1)$, then the random variable $X = F^{-1}(U)$ has cumulative distribution function $F$.*

*Proof.* By the right-continuity and monotonicity of $F$, for every $x \in \mathbb{R}$ and $u \in (0, 1)$, the equivalence $F^{-1}(u) \le x \iff u \le F(x)$ holds. Consequently, $\mathbb{P}(F^{-1}(U) \le x) = \mathbb{P}(U \le F(x)) = F(x)$. $\blacksquare$

---

## 2. Pseudo-Random Number Generation (`src/random/rng.ts`)

### 2.1 Algorithm: 32-Bit Xoshiro128** Seeded via SplitMix32

> **Implementation Truth**: The live implementation in `packages/core/src/random/rng.ts` uses pure 32-bit unsigned arithmetic (**Xoshiro128\*\***, Blackman & Vigna, 2021) seeded via **SplitMix32** (Steele et al., 2014). Replacing an earlier `BigInt` draft avoids arbitrary-precision bit-growth bugs while achieving zero-allocation throughput.

```mermaid
flowchart LR
    SEED["Numeric or FNV-1a String Seed"] --> SM["SplitMix32 State Expander\n4 x 32-bit unsigned words (s0, s1, s2, s3)"]
    SM --> XO["Xoshiro128** Scrambler\nrotl32(s1 * 5, 7) * 9 mod 2^32"]
    XO --> HI["Draw a = u32 >>> 5 (27 bits)"]
    XO --> LO["Draw b = u32 >>> 6 (26 bits)"]
    HI & LO --> F64["53-bit IEEE-754 Float\n(a * 2^26 + b) / 2^53 in [0, 1)"]
```

Let $(s_0, s_1, s_2, s_3) \in (\mathbb{Z}/2^{32}\mathbb{Z})^4 \setminus \{0\}$ denote the 128-bit internal state. Each 32-bit step executes:

$$r = \operatorname{rotl}_{32}(5 s_1 \bmod 2^{32},\, 7) \cdot 9 \pmod{2^{32}}$$

followed by the linear $\mathbb{F}_2$-engine transition:

$$t = (s_1 \ll 9) \bmod 2^{32}, \quad s_2 \leftarrow s_2 \oplus s_0, \quad s_3 \leftarrow s_3 \oplus s_1, \quad s_1 \leftarrow s_1 \oplus s_2, \quad s_0 \leftarrow s_0 \oplus s_3, \quad s_2 \leftarrow s_2 \oplus t, \quad s_3 \leftarrow \operatorname{rotl}_{32}(s_3, 11)$$

- **Period**: $2^{128} - 1 \approx 3.40 \times 10^{38}$ (maximal for a 128-bit linear transition over $\mathbb{F}_2$).
- **Full 53-Bit Double Precision**: `next()` combines 27 bits from one output and 26 bits from the next into $(a \cdot 2^{26} + b) / 2^{53} \in [0, 1)$, populating every significand bit of an IEEE-754 `number`.
- **String Seeding**: String seeds are hashed via 32-bit FNV-1a (offset basis `0x811c9dc5`, prime `0x01000193`) before SplitMix32 expansion. When no seed is provided, `crypto.getRandomValues` initializes the 4-word `Uint32Array`.

### 2.2 Gaussian Variate Generation: Box–Muller Polar Transform

Given independent $U_1, U_2 \sim \mathcal{U}(0, 1)$ (with $U_1$ clamped away from $0$), the **Box–Muller transform** (Box & Muller, 1958) produces two independent standard normal variates $Z_1, Z_2 \sim \mathcal{N}(0, 1)$:

$$Z_1 = \sqrt{-2\ln U_1}\cos(2\pi U_2), \qquad Z_2 = \sqrt{-2\ln U_1}\sin(2\pi U_2)$$

*Proof.* In polar coordinates $(R, \Theta)$ with $R^2 = Z_1^2 + Z_2^2$ and $\Theta = \operatorname{atan2}(Z_2, Z_1)$, the joint density of two independent $\mathcal{N}(0, 1)$ variables factors as:

$$f_{Z_1, Z_2}(z_1, z_2)\,dz_1\,dz_2 = \frac{1}{2\pi} e^{-(z_1^2 + z_2^2)/2}\,dz_1\,dz_2 = \left(\frac{1}{2} e^{-r^2/2}\,d(r^2)\right)\left(\frac{d\theta}{2\pi}\right)$$

Thus $R^2 \sim \operatorname{Exp}(1/2)$ (sampled via $-2\ln U_1$) and $\Theta \sim \mathcal{U}(0, 2\pi)$ (sampled via $2\pi U_2$) are independent. $\blacksquare$

---

## 3. Special Mathematical Functions (`src/distributions/mathUtils.ts`)

Non-elementary densities, CDFs, and quantiles depend on four high-precision numerical routines:

1. **Lanczos Approximation to $\ln \Gamma(z)$** (Lanczos, 1964): For $\operatorname{Re}(z) > \frac{1}{2}$ with $g = 7$ and 9 optimized coefficients $c_0, \dots, c_8$:
   $$\ln \Gamma(z + 1) = \frac{1}{2}\ln(2\pi) + \left(z + \frac{1}{2}\right)\ln\!\left(z + g + \frac{1}{2}\right) - \left(z + g + \frac{1}{2}\right) + \ln\!\left(c_0 + \sum_{k=1}^{8} \frac{c_k}{z + k}\right)$$
   extended to $z < \frac{1}{2}$ via Euler's reflection formula $\Gamma(z)\Gamma(1 - z) = \pi / \sin(\pi z)$, yielding relative error $< 10^{-14}$.
2. **Regularized Lower Incomplete Gamma $P(a, x) = \frac{1}{\Gamma(a)}\int_0^x t^{a-1}e^{-t}\,dt$**: Uses the convergent power series $e^{-x} x^a \sum_{n=0}^\infty \frac{x^n}{\Gamma(a + n + 1)}$ for $x < a + 1$, and Lentz's modified continued fraction for the complementary upper integral $Q(a, x) = 1 - P(a, x)$ when $x \ge a + 1$ (Press et al., 2007).
3. **Regularized Incomplete Beta $I_x(a, b) = \frac{1}{B(a, b)}\int_0^x t^{a-1}(1-t)^{b-1}\,dt$**: Evaluated via Lentz's continued fraction with symmetry reflection $I_x(a, b) = 1 - I_{1-x}(b, a)$ whenever $x > (a + 1)/(a + b + 2)$ for rapid convergence.
4. **Acklam Rational Approximation to $\Phi^{-1}(p)$** (Acklam, 2003): Piecewise rational minimax approximation across central and tail regions achieving relative error $< 1.15 \times 10^{-9}$ across $(0, 1)$, used for confidence intervals and inverse-normal QMC transforms.

---

## 4. Complete Implemented Distribution Catalog (`src/distributions/`)

The registry (`ALL_DISTRIBUTIONS`) implements **22 distributions** (14 continuous, 8 discrete) with strict parameter validation (`validateDistributionParameters`).

### 4.1 Continuous Distributions (`src/distributions/continuous.ts`)

| Type Key | Parameters & Domain | PDF $f(x)$ | Mean $\mathbb{E}[X]$ & Variance $\operatorname{Var}(X)$ | Sampling Algorithm |
| :--- | :--- | :--- | :--- | :--- |
| `uniform` | $a < b$ | $\frac{1}{b-a}\,\mathbf{1}_{[a,b]}(x)$ | $\frac{a+b}{2}$, $\frac{(b-a)^2}{12}$ | Inverse CDF: $a + U(b - a)$ |
| `normal` | $\mu \in \mathbb{R},\; \sigma > 0$ | $\frac{1}{\sigma\sqrt{2\pi}} e^{-\frac{(x-\mu)^2}{2\sigma^2}}$ | $\mu$, $\sigma^2$ | Box–Muller transform |
| `exponential` | $\lambda > 0$ | $\lambda e^{-\lambda x}\,\mathbf{1}_{[0,\infty)}(x)$ | $\frac{1}{\lambda}$, $\frac{1}{\lambda^2}$ | Inverse CDF: $-\frac{1}{\lambda}\ln(1 - U)$ |
| `gamma` | $k > 0,\; \theta > 0$ | $\frac{x^{k-1}e^{-x/\theta}}{\Gamma(k)\theta^k}\,\mathbf{1}_{(0,\infty)}(x)$ | $k\theta$, $k\theta^2$ | Marsaglia–Tsang (2000) rejection + $U^{1/k}$ boost for $k < 1$ |
| `beta` | $\alpha > 0,\; \beta > 0$ | $\frac{x^{\alpha-1}(1-x)^{\beta-1}}{B(\alpha,\beta)}\,\mathbf{1}_{[0,1]}(x)$ | $\frac{\alpha}{\alpha+\beta}$, $\frac{\alpha\beta}{(\alpha+\beta)^2(\alpha+\beta+1)}$ | Gamma ratio: $\frac{G_\alpha}{G_\alpha + G_\beta}$ |
| `weibull` | $k > 0,\; \lambda > 0$ | $\frac{k}{\lambda}\left(\frac{x}{\lambda}\right)^{k-1} e^{-(x/\lambda)^k}$ | $\lambda\Gamma\!\left(1+\frac{1}{k}\right)$, $\lambda^2\!\left[\Gamma\!\left(1+\frac{2}{k}\right)-\Gamma^2\!\left(1+\frac{1}{k}\right)\right]$ | Inverse CDF: $\lambda(-\ln(1 - U))^{1/k}$ |
| `lognormal` | $\mu \in \mathbb{R},\; \sigma > 0$ | $\frac{1}{x\sigma\sqrt{2\pi}} e^{-\frac{(\ln x-\mu)^2}{2\sigma^2}}$ | $e^{\mu+\sigma^2/2}$, $(e^{\sigma^2}-1)e^{2\mu+\sigma^2}$ | Exponential of Normal: $\exp(\mu + \sigma Z)$ |
| `triangular` | $a \le c \le b,\; a < b$ | Piecewise linear peaking at $c$ with height $\frac{2}{b-a}$ | $\frac{a+b+c}{3}$, $\frac{a^2+b^2+c^2-ab-ac-bc}{18}$ | Exact piecewise inverse CDF |
| `chi-square` | $\nu > 0$ | $\frac{x^{\nu/2-1}e^{-x/2}}{2^{\nu/2}\Gamma(\nu/2)}$ | $\nu$, $2\nu$ | Gamma specialization: $\operatorname{Gamma}(\nu/2, 2)$ |
| `student-t` | $\nu > 0$ | $\frac{\Gamma(\frac{\nu+1}{2})}{\sqrt{\nu\pi}\Gamma(\frac{\nu}{2})}\left(1+\frac{x^2}{\nu}\right)^{-(\nu+1)/2}$ | $0$ ($\nu > 1$), $\frac{\nu}{\nu-2}$ ($\nu > 2$) | Normal / Chi-Square ratio: $Z / \sqrt{\chi^2_\nu / \nu}$ |
| `f-distribution` | $d_1 > 0,\; d_2 > 0$ | $\frac{\sqrt{\frac{(d_1 x)^{d_1} d_2^{d_2}}{(d_1 x + d_2)^{d_1+d_2}}}}{x\,B(d_1/2, d_2/2)}$ | $\frac{d_2}{d_2-2}$ ($d_2 > 2$), exact finite for $d_2 > 4$ | Scaled Chi-Square ratio: $\frac{\chi^2_{d_1}/d_1}{\chi^2_{d_2}/d_2}$ |
| `cauchy` | $x_0 \in \mathbb{R},\; \gamma > 0$ | $\frac{1}{\pi\gamma\left[1 + \left(\frac{x-x_0}{\gamma}\right)^2\right]}$ | Undefined, Undefined | Inverse CDF: $x_0 + \gamma \tan(\pi(U - \frac{1}{2}))$ |
| `laplace` | $\mu \in \mathbb{R},\; b > 0$ | $\frac{1}{2b} e^{-\frac{|x-\mu|}{b}}$ | $\mu$, $2b^2$ | Inverse CDF: $\mu - b\,\operatorname{sgn}(U - \frac{1}{2})\ln(1 - 2|U - \frac{1}{2}|)$ |
| `pareto` | $x_m > 0,\; \alpha > 0$ | $\frac{\alpha x_m^\alpha}{x^{\alpha+1}}\,\mathbf{1}_{[x_m,\infty)}(x)$ | $\frac{\alpha x_m}{\alpha-1}$ ($\alpha > 1$), $\frac{x_m^2\alpha}{(\alpha-1)^2(\alpha-2)}$ ($\alpha > 2$) | Inverse CDF: $x_m (1 - U)^{-1/\alpha}$ |

### 4.2 Discrete Distributions (`src/distributions/discrete.ts`)

| Type Key | Parameters | PMF $p(k)$ | Mean & Variance | Sampling Algorithm |
| :--- | :--- | :--- | :--- | :--- |
| `bernoulli` | $p \in [0, 1]$ | $p^k(1-p)^{1-k},\; k \in \{0, 1\}$ | $p$, $p(1-p)$ | Threshold test $\mathbf{1}_{U < p}$ |
| `binomial` | $n \in \mathbb{Z}_{\ge 1},\; p \in [0, 1]$ | $\binom{n}{k}p^k(1-p)^{n-k}$ | $np$, $np(1-p)$ | Sum of $n$ Bernoulli draws / inverse CDF |
| `poisson` | $\lambda > 0$ | $\frac{\lambda^k e^{-\lambda}}{k!},\; k \in \mathbb{Z}_{\ge 0}$ | $\lambda$, $\lambda$ | Knuth multiplicative method ($\lambda < 30$) / Gaussian or Gamma-interarrival for large $\lambda$ |
| `geometric` | $p \in (0, 1]$ | $(1-p)^{k-1} p$ | $\frac{1}{p}$, $\frac{1-p}{p^2}$ | Inverse CDF: $\lceil \ln(1-U)/\ln(1-p) \rceil$ |
| `negative-binomial` | $r > 0,\; p \in (0, 1]$ | $\binom{k+r-1}{k} p^r (1-p)^k$ | $\frac{r(1-p)}{p}$, $\frac{r(1-p)}{p^2}$ | Gamma–Poisson mixture: $\operatorname{Poisson}(\operatorname{Gamma}(r, \frac{1-p}{p}))$ |
| `discrete-uniform` | $a \le b,\; a, b \in \mathbb{Z}$ | $\frac{1}{b-a+1},\; k \in \{a, \dots, b\}$ | $\frac{a+b}{2}$, $\frac{(b-a+1)^2-1}{12}$ | $a + \lfloor U(b - a + 1) \rfloor$ |
| `categorical` | Probabilities $(p_1, \dots, p_K)$ | $p_k,\; \sum_k p_k = 1$ | Discrete index expectation | Cumulative probability search |
| `hypergeometric` | $N \in \mathbb{Z}_{\ge 1},\; K \in \{0,\dots,N\},\; n \in \{0,\dots,N\}$ | $\frac{\binom{K}{k}\binom{N-K}{n-k}}{\binom{N}{n}}$ | $n\frac{K}{N}$, $n\frac{K}{N}\frac{N-K}{N}\frac{N-n}{N-1}$ | Sequential urn sampling without replacement |

> **Moment Existence Note**: `Cauchy`, `Laplace`, `Pareto`, and `Hypergeometric` are implemented in `@quanteon/core/distributions` (and `quantcore`). Note that `Cauchy` has undefined mean and variance, `Pareto` has undefined mean for $\alpha \le 1$ and infinite variance for $\alpha \le 2$, and Student-$t$ has undefined mean for $\nu \le 1$ and infinite variance for $\nu \le 2$.

---

## 5. Online Higher-Order Moments & Adaptive Histograms (`src/statistics/accumulator.ts`)

### 5.1 Terriberry–Pébay One-Pass Moments up to 4th Order

`StatisticalAccumulator` maintains running unnormalized central moment sums $M_k = \sum_{i=1}^n (x_i - \bar{x}_n)^k$ for $k \in \{2, 3, 4\}$ via Pébay's (2008) generalization of Welford's (1962) algorithm. Upon arrival of observation $x_n$, setting $\delta = x_n - m_{1,n-1}$, $\delta_n = \delta / n$, $\delta_{n2} = \delta_n^2$, and $t_1 = \delta \cdot \delta_n \cdot (n - 1)$:

$$m_{1,n} = m_{1,n-1} + \delta_n$$
$$M_{4,n} = M_{4,n-1} + t_1 \delta_{n2}(n^2 - 3n + 3) + 6 \delta_{n2} M_{2,n-1} - 4 \delta_n M_{3,n-1}$$
$$M_{3,n} = M_{3,n-1} + t_1 \delta_n (n - 2) - 3 \delta_n M_{2,n-1}$$
$$M_{2,n} = M_{2,n-1} + t_1$$

Unbiased sample variance, skewness, excess kurtosis, and standard error follow immediately in $\mathcal{O}(1)$ space:

$$s^2 = \frac{M_2}{n - 1}, \qquad \gamma_1 = \frac{\sqrt{n}\, M_3}{M_2^{3/2}}, \qquad \gamma_2 = \frac{n\, M_4}{M_2^2} - 3, \qquad \operatorname{SE} = \frac{s}{\sqrt{n}}$$

### 5.2 Reservoir Quantiles & Adaptive Histogram Binning

To bound memory during large simulations while preserving accurate empirical quantile estimation, `StatisticalAccumulator` stores up to `maxStoredSamples` realizations via Vitter's (1985) **Algorithm R reservoir sampling** (each observation $i > K$ replaces a uniformly random slot with probability $K/i$, guaranteeing an exact uniform subsample).

For histogram construction (`computeHistogram`):
- **Discrete / Binary Detection**: When no explicit bin count is requested and the sample contains $\le 12$ distinct values (e.g., $\{0, 4\}$ in Monte Carlo $\pi$ estimation), bins are placed at the **exact observed discrete values** rather than continuous midpoints.
- **Continuous Data (Freedman–Diaconis Rule)** (Freedman & Diaconis, 1981): Optimal bin width minimizes asymptotic integrated mean squared error (AMISE) against the true density:
  $$h = 2 \cdot \operatorname{IQR}(x) \cdot n^{-1/3}, \qquad B = \operatorname{clip}\!\left(\operatorname{round}\!\left(\frac{x_{\max} - x_{\min}}{h}\right),\, 10,\, 80\right)$$
  falling back to Sturges' rule $B = 1 + 3.322 \log_{10} n$ when $\operatorname{IQR}(x) = 0$.

---

## References (APA 7th Edition)

- Acklam, P. J. (2003). *An algorithm for computing the inverse normal cumulative distribution function*. https://web.archive.org/web/20151110174102/http://home.online.no/~pjacklam/notes/invnorm/
- Blackman, D., & Vigna, S. (2021). Scrambled linear pseudorandom number generators. *ACM Transactions on Mathematical Software*, *47*(4), Article 36, 1–32. https://doi.org/10.1145/3460772
- Box, G. E. P., & Muller, M. E. (1958). A note on the generation of random normal deviates. *The Annals of Mathematical Statistics*, *29*(2), 610–611. https://doi.org/10.1214/aoms/1177706645
- Freedman, D., & Diaconis, P. (1981). On the histogram as a density estimator: $L_2$ theory. *Zeitschrift für Wahrscheinlichkeitstheorie und Verwandte Gebiete*, *57*(4), 453–476. https://doi.org/10.1007/BF01025868
- Kolmogorov, A. N. (1956). *Foundations of the theory of probability* (2nd English ed., N. Morrison, Trans.). Chelsea Publishing Company. (Original work published 1933)
- Lanczos, C. (1964). A precision approximation of the gamma function. *Journal of the Society for Industrial and Applied Mathematics: Series B, Numerical Analysis*, *1*(1), 86–96. https://doi.org/10.1137/0701008
- Marsaglia, G., & Tsang, W. W. (2000). A simple method for generating gamma variables. *ACM Transactions on Mathematical Software*, *26*(3), 363–372. https://doi.org/10.1145/358407.358414
- Pébay, P. (2008). *Formulas for robust, one-pass parallel computation of covariances and arbitrary-order statistical moments* (Report No. SAND2008-6212). Sandia National Laboratories. https://doi.org/10.2172/1028931
- Press, W. H., Teukolsky, S. A., Vetterling, W. T., & Flannery, B. P. (2007). *Numerical recipes: The art of scientific computing* (3rd ed.). Cambridge University Press.
- Steele, G. L., Jr., Lea, D., & Flood, C. H. (2014). Fast splittable pseudorandom number generators. *ACM SIGPLAN Notices*, *49*(10), 453–472. https://doi.org/10.1145/2714064.2660195
- Vitter, J. S. (1985). Random sampling with a reservoir. *ACM Transactions on Mathematical Software*, *11*(1), 37–57. https://doi.org/10.1145/3147.3165
- Welford, B. P. (1962). Note on a method for calculating corrected sums of squares and products. *Technometrics*, *4*(3), 419–420. https://doi.org/10.1080/00401706.1962.10490022
