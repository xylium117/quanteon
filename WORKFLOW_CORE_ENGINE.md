# Quanteon Core Engine - Phased Implementation Workflow

## Overview

This workflow completes the **Distribution**, **Statistics**, and **Computation** phases of the core engine. Each phase is broken into **independent, API-limit-safe modules** that can be executed sequentially or in parallel.

---

## Phase 1: Continuous Probability Distributions

### Target: `quanteon-core/src/distributions/continuous.rs`

**Dependencies:** `statrs 0.16` (already in Cargo.toml), `params.rs` (existing), `rng` module (existing)

### Module 1.1: Distribution Infrastructure & Base Traits
- [ ] Create `continuous.rs` module file with imports
- [ ] Define `ContinuousParams` trait for shared parameter patterns
- [ ] Implement `validate_positive`, `validate_finite` helpers using `params` validators
- [ ] Add re-exports in `mod.rs` (already present)

### Module 1.2: Normal Distribution (Foundation)
- [ ] Struct `Normal { mean: f64, std_dev: f64 }`
- [ ] PDF: `1/(σ√2π) * exp(-(x-μ)²/2σ²)`
- [ ] CDF: `0.5 * (1 + erf((x-μ)/(σ√2)))` via `statrs::erf`
- [ ] Quantile: `μ + σ√2 * erf_inv(2p-1)` via `statrs::erf_inv`
- [ ] Sampling: Box-Muller transform (or Ziggurat via `rand_distr`)
- [ ] Moments: mean, variance, skewness=0, kurtosis=0, entropy=0.5*ln(2πeσ²)
- [ ] MLE fit: sample mean & std dev
- [ ] Tests: symmetry, 68-95-99.7 rule, quantile accuracy

### Module 1.3: LogNormal Distribution
- [ ] Struct `LogNormal { mu: f64, sigma: f64 }` (params of underlying Normal)
- [ ] PDF/CDF/Quantile: delegate to Normal(ln x; μ, σ) / x
- [ ] Sampling: exp(Normal(mu, sigma).sample(rng))
- [ ] Moments: mean=exp(μ+σ²/2), var=(exp(σ²)-1)exp(2μ+σ²)
- [ ] MLE fit: fit Normal to log(data)
- [ ] Tests: log-transform roundtrip, positive support

### Module 1.4: Beta Distribution
- [ ] Struct `Beta { alpha: f64, beta: f64 }` (both > 0)
- [ ] PDF: `x^(α-1)(1-x)^(β-1) / B(α,β)` via `statrs::beta`
- [ ] CDF: Incomplete beta `I_x(α,β)` via `statrs::beta_inc`
- [ ] Quantile: Inverse incomplete beta via `statrs::beta_inc_inv`
- [ ] Sampling: Gamma(α,1)/(Gamma(α,1)+Gamma(β,1)) or `rand_distr::Beta`
- [ ] Moments: mean=α/(α+β), var=αβ/((α+β)²(α+β+1))
- [ ] MLE fit: Newton-Raphson on digamma equations (statrs::digamma)
- [ ] Tests: symmetry Beta(a,a), uniform Beta(1,1), boundary behavior

### Module 1.5: Gamma Distribution
- [ ] Struct `Gamma { shape: f64, rate: f64 }` (both > 0) — rate parameterization
- [ ] PDF: `rate^shape / Γ(shape) * x^(shape-1) * exp(-rate*x)` via `statrs::gamma`
- [ ] CDF: Lower incomplete gamma `γ(shape, rate*x)/Γ(shape)` via `statrs::gamma_inc`
- [ ] Quantile: Inverse incomplete gamma via `statrs::gamma_inc_inv`
- [ ] Sampling: Marsaglia-Tsang method (shape ≥ 1) + transformation (shape < 1)
- [ ] Moments: mean=shape/rate, var=shape/rate², skew=2/√shape, kurt=6/shape
- [ ] MLE fit: Newton-Raphson on digamma (statrs::digamma)
- [ ] Tests: Gamma(n,1) = χ²(2n)/2, sum of exponentials

### Module 1.6: Exponential Distribution
- [ ] Struct `Exponential { rate: f64 }` — special case Gamma(1, rate)
- [ ] PDF: `rate * exp(-rate*x)`
- [ ] CDF: `1 - exp(-rate*x)`
- [ ] Quantile: `-ln(1-p)/rate`
- [ ] Sampling: `-ln(u)/rate` (inverse transform)
- [ ] Moments: mean=1/rate, var=1/rate²
- [ ] MLE fit: `1/mean(data)`
- [ ] Tests: memoryless property, relationship to Poisson process

### Module 1.7: Uniform Distribution
- [ ] Struct `Uniform { min: f64, max: f64 }` (min < max)
- [ ] PDF: `1/(max-min)` for x∈[min,max]
- [ ] CDF: `(x-min)/(max-min)`
- [ ] Quantile: `min + p*(max-min)`
- [ ] Sampling: `min + (max-min)*u`
- [ ] Moments: mean=(min+max)/2, var=(max-min)²/12
- [ ] Entropy: ln(max-min)
- [ ] MLE fit: min=min(data), max=max(data)
- [ ] Tests: constant PDF, boundary inclusive/exclusive

### Module 1.8: Weibull Distribution
- [ ] Struct `Weibull { shape: f64, scale: f64 }` (both > 0)
- [ ] PDF: `(k/λ)(x/λ)^(k-1)exp(-(x/λ)^k)`
- [ ] CDF: `1 - exp(-(x/λ)^k)`
- [ ] Quantile: `λ(-ln(1-p))^(1/k)`
- [ ] Sampling: `scale * (-ln(u))^(1/shape)`
- [ ] Moments: mean=λΓ(1+1/k), var=λ²[Γ(1+2/k)-Γ(1+1/k)²]
- [ ] MLE fit: Newton-Raphson on profile likelihood
- [ ] Tests: Exponential=Weibull(1,λ), Rayleigh=Weibull(2,λ/√2)

### Module 1.9: Pareto Distribution (Type I)
- [ ] Struct `Pareto { x_min: f64, alpha: f64 }` (x_min>0, alpha>0)
- [ ] PDF: `α*x_min^α / x^(α+1)` for x≥x_min
- [ ] CDF: `1 - (x_min/x)^α`
- [ ] Quantile: `x_min/(1-p)^(1/α)`
- [ ] Sampling: `x_min/(1-u)^(1/alpha)`
- [ ] Moments: mean=α*x_min/(α-1) for α>1, var=α*x_min²/((α-1)²(α-2)) for α>2
- [ ] MLE fit: α = n/∑ln(x_i/x_min)
- [ ] Tests: power-law tail, scale invariance

### Module 1.10: Student's t Distribution
- [ ] Struct `StudentT { df: f64, loc: f64, scale: f64 }` (df>0, scale>0)
- [ ] PDF: `Γ((ν+1)/2)/(√(νπ)Γ(ν/2)σ) * (1+(x-μ)²/(νσ²))^(-(ν+1)/2)`
- [ ] CDF: `0.5 + (x-μ)/σ * ...` via `statrs::student_t_cdf` or regularized beta
- [ ] Quantile: Inverse via `statrs::student_t_quantile` or beta inverse
- [ ] Sampling: Normal(0,1)/√(ChiSquared(df)/df) * scale + loc
- [ ] Moments: mean=loc (df>1), var=scale²*df/(df-2) (df>2)
- [ ] MLE fit: EM algorithm or fixed-point iteration
- [ ] Tests: df→∞ → Normal, Cauchy=StudentT(1,0,1)

### Module 1.11: Chi-Squared Distribution
- [ ] Struct `ChiSquared { df: f64 }` — special case Gamma(df/2, 1/2)
- [ ] Delegate to Gamma implementation
- [ ] MLE fit: Not typically fitted (df is integer dof)
- [ ] Tests: sum of squares of standard normals

### Module 1.12: F Distribution
- [ ] Struct `FDistribution { df1: f64, df2: f64 }` — ratio of scaled ChiSquared
- [ ] PDF/CDF via regularized incomplete beta
- [ ] Sampling: `(ChiSquared(df1)/df1) / (ChiSquared(df2)/df2)`
- [ ] Tests: relationship to t² (df1=1)

---

## Phase 2: Discrete Probability Distributions

### Target: `quanteon-core/src/distributions/discrete.rs`

### Module 2.1: Binomial Distribution
### Module 2.2: Poisson Distribution
### Module 2.3: Negative Binomial Distribution
### Module 2.4: Geometric Distribution
### Module 2.5: Hypergeometric Distribution
### Module 2.6: Categorical Distribution

---

## Phase 3: Composite Distributions

### Target: `quanteon-core/src/distributions/composite.rs`

### Module 3.1: Mixture Distribution
### Module 3.2: Truncated Distribution
### Module 3.3: Shifted/Scaled Distribution
### Module 3.4: Empirical Distribution

---

## Phase 4: Statistics Module Completion

### Target: Complete `quanteon-core/src/stats/` submodules

### Module 4.1: Correlation (`correlation.rs`)
- Pearson, Spearman, Kendall tau, Distance correlation

### Module 4.2: Hypothesis Testing (`hypothesis.rs`)
- t-tests (one-sample, two-sample, paired)
- KS test, Chi-squared GOF
- Shapiro-Wilk, Anderson-Darling normality tests

### Module 4.3: Online/Streaming (`online.rs`)
- Welford's algorithm (mean/variance)
- t-digest / KLL quantiles
- Online correlation

### Module 4.4: Robust Statistics (`robust.rs`)
- MAD, Trimmed mean, Winsorized mean
- Huber M-estimator

### Module 4.5: Bootstrap (`bootstrap.rs`)
- Percentile, BCa, Studentized CIs

---

## Phase 5: Computation Kernel Completion

### Target: Complete `quanteon-core/src/compute/` submodules

### Module 5.1: Monte Carlo Engine (`monte_carlo.rs`)
- Multi-threaded simulation
- Variance reduction (antithetic, control variates, importance sampling)

### Module 5.2: Quasi-Monte Carlo (`quasi_monte_carlo.rs`)
- Sobol, Halton, Faure sequences
- Scrambling, randomization

### Module 5.3: Analytical Pricing (`analytical.rs`)
- Black-Scholes, Bachelier
- Asian, Barrier, Lookback, Binary, Cliquet options

### Module 5.4: Vectorized Operations (`vectorized.rs`)
- SIMD-friendly layouts
- Batch processing

### Module 5.5: Parallel Execution (`parallel.rs`)
- Rayon work-stealing
- Progress reporting

### Module 5.6: Sensitivity Analysis (`sensitivity.rs`)
- Greeks: Delta, Gamma, Vega, Theta, Rho
- Pathwise derivatives, Likelihood ratio, Adjoint

---

## Execution Strategy

### For API Limit Safety:
1. **Each Module = One Task** — Execute independently
2. **Batch Related Modules** — Group 2-3 small modules per session
3. **Test Incrementally** — Run `cargo test` after each module
4. **Commit Frequently** — Git commit after each completed module

### Suggested Session Order:
```
Session 1: Modules 1.1 - 1.3 (Infrastructure + Normal + LogNormal)
Session 2: Modules 1.4 - 1.5 (Beta + Gamma — heavy statrs usage)
Session 3: Modules 1.6 - 1.8 (Exponential + Uniform + Weibull)
Session 4: Modules 1.9 - 1.12 (Pareto + StudentT + ChiSquared + F)
Session 5: Phase 2 Discrete (all 6 modules - simpler)
Session 6: Phase 3 Composite (all 4 modules)
Session 7: Phase 4 Statistics (5 submodules)
Session 8: Phase 5 Computation (6 submodules)
```

---

## Validation Checklist per Module

- [ ] Parameter validation in constructor (using `params` validators)
- [ ] All `Distribution` trait methods implemented
- [ ] Numerical accuracy tests (compare to known values)
- [ ] Edge case tests (boundaries, extreme parameters)
- [ ] Property-based tests (proptest) for mathematical identities
- [ ] Benchmark for sampling performance
- [ ] Documentation with examples

---

## Dependencies Between Phases

```
Phase 1 (Continuous) ──────┐
                           ├──→ Phase 3 (Composite) ←── Phase 2 (Discrete)
Phase 4 (Statistics) ──────┘
                           │
                           └──→ Phase 5 (Computation) ←── Phase 1, 4
```

**Phase 1 is the critical path** — everything else depends on it.

---

## Quick Start Commands

```bash
# After each module:
cargo test --package quanteon-core distributions::continuous::<module_name>
cargo bench --package quanteon-core <module_name>  # if benchmarks added

# Full test suite:
cargo test --package quanteon-core
cargo test --workspace
```

---

## Notes

- Use `statrs` for all special functions (erf, gamma, beta, digamma, student_t)
- Use `rand_distr` where available for sampling (falls back to custom impl)
- All parameter validation via `params::validate_params!` macro
- Maintain `f64` precision throughout; `f32` support via `num_traits::Float` if needed
- Follow existing code style in `mod.rs` and `params.rs`