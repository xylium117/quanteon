# Core Engine Implementation - Task Checklist

## Phase 1: Continuous Distributions (12 modules)

| # | Module | File | Status | Notes |
|---|--------|------|--------|-------|
| 1.1 | Infrastructure & Base | `continuous.rs` | ⬜ | Create file, imports, helpers |
| 1.2 | Normal | `continuous.rs` | ⬜ | Foundation for LogNormal, StudentT |
| 1.3 | LogNormal | `continuous.rs` | ⬜ | Delegates to Normal |
| 1.4 | Beta | `continuous.rs` | ⬜ | Uses statrs beta functions |
| 1.5 | Gamma | `continuous.rs` | ⬜ | Uses statrs gamma functions |
| 1.6 | Exponential | `continuous.rs` | ⬜ | Special case Gamma(1, rate) |
| 1.7 | Uniform | `continuous.rs` | ⬜ | Simple closed-form |
| 1.8 | Weibull | `continuous.rs` | ⬜ | Uses gamma for moments |
| 1.9 | Pareto | `continuous.rs` | ⬜ | Power-law, simple MLE |
| 1.10 | StudentT | `continuous.rs` | ⬜ | Uses statrs student_t |
| 1.11 | ChiSquared | `continuous.rs` | ⬜ | Special case Gamma(df/2, 1/2) |
| 1.12 | F | `continuous.rs` | ⬜ | Ratio of ChiSquared |

## Phase 2: Discrete Distributions (6 modules)

| # | Module | File | Status |
|---|--------|------|--------|
| 2.1 | Binomial | `discrete.rs` | ⬜ |
| 2.2 | Poisson | `discrete.rs` | ⬜ |
| 2.3 | NegativeBinomial | `discrete.rs` | ⬜ |
| 2.4 | Geometric | `discrete.rs` | ⬜ |
| 2.5 | Hypergeometric | `discrete.rs` | ⬜ |
| 2.6 | Categorical | `discrete.rs` | ⬜ |

## Phase 3: Composite Distributions (4 modules)

| # | Module | File | Status |
|---|--------|------|--------|
| 3.1 | Mixture | `composite.rs` | ⬜ |
| 3.2 | Truncated | `composite.rs` | ⬜ |
| 3.3 | Shifted/Scaled | `composite.rs` | ⬜ |
| 3.4 | Empirical | `composite.rs` | ⬜ |

## Phase 4: Statistics (5 submodules)

| # | Module | File | Status |
|---|--------|------|--------|
| 4.1 | Correlation | `stats/correlation.rs` | ⬜ |
| 4.2 | Hypothesis Testing | `stats/hypothesis.rs` | ⬜ |
| 4.3 | Online/Streaming | `stats/online.rs` | ⬜ |
| 4.4 | Robust Statistics | `stats/robust.rs` | ⬜ |
| 4.5 | Bootstrap | `stats/bootstrap.rs` | ⬜ |

## Phase 5: Computation Kernel (6 submodules)

| # | Module | File | Status |
|---|--------|------|--------|
| 5.1 | Monte Carlo | `compute/monte_carlo.rs` | ⬜ |
| 5.2 | Quasi-Monte Carlo | `compute/quasi_monte_carlo.rs` | ⬜ |
| 5.3 | Analytical Pricing | `compute/analytical.rs` | ⬜ |
| 5.4 | Vectorized Ops | `compute/vectorized.rs` | ⬜ |
| 5.5 | Parallel Execution | `compute/parallel.rs` | ⬜ |
| 5.6 | Sensitivity/Greeks | `compute/sensitivity.rs` | ⬜ |

---

## Session Tracking

### Session 1: Modules 1.1-1.3
- [ ] 1.1 Infrastructure
- [ ] 1.2 Normal
- [ ] 1.3 LogNormal
- [ ] Tests pass: `cargo test --package quanteon-core distributions::continuous`

### Session 2: Modules 1.4-1.5
- [ ] 1.4 Beta
- [ ] 1.5 Gamma
- [ ] Tests pass

### Session 3: Modules 1.6-1.8
- [ ] 1.6 Exponential
- [ ] 1.7 Uniform
- [ ] 1.8 Weibull
- [ ] Tests pass

### Session 4: Modules 1.9-1.12
- [ ] 1.9 Pareto
- [ ] 1.10 StudentT
- [ ] 1.11 ChiSquared
- [ ] 1.12 F
- [ ] Tests pass

### Session 5: Phase 2 Discrete
- [ ] All 6 modules
- [ ] Tests pass

### Session 6: Phase 3 Composite
- [ ] All 4 modules
- [ ] Tests pass

### Session 7: Phase 4 Statistics
- [ ] All 5 submodules
- [ ] Tests pass

### Session 8: Phase 5 Computation
- [ ] All 6 submodules
- [ ] Tests pass

---

## Commands

```bash
# Run tests for specific module
cargo test --package quanteon-core -- distributions::continuous::normal

# Run all distribution tests
cargo test --package quanteon-core -- distributions

# Run full test suite
cargo test --workspace

# Check compilation
cargo check --package quanteon-core
```