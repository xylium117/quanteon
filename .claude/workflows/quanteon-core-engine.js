export const meta = {
  name: 'quanteon-core-engine',
  description: 'Build core engine - distributions, RNG, statistics, computation kernel',
  phases: [
    { title: 'Design', detail: 'Architecture and API design for core engine' },
    { title: 'Distributions', detail: 'Probability distributions (normal, lognormal, beta, gamma, etc.)' },
    { title: 'RNG', detail: 'Random number generation with multiple algorithms' },
    { title: 'Statistics', detail: 'Statistical functions (moments, quantiles, correlations)' },
    { title: 'Computation', detail: 'Monte Carlo engine, analytical solvers, vectorization' },
    { title: 'Testing', detail: 'Property-based tests, numerical accuracy, benchmarks' },
  ],
}

phase('Design')
const design = await agent(`
Design the Quanteon core engine architecture. Consider:

1. **Distribution System**: 
   - Trait/interface for Distribution with methods: pdf, cdf, quantile, sample, mean, variance, entropy
   - Support for: Normal, LogNormal, Beta, Gamma, Exponential, Uniform, Weibull, Pareto, StudentT, ChiSquared, F, Binomial, Poisson, NegativeBinomial, Geometric, Hypergeometric, Categorical, Mixture, Empirical
   - Parameter validation and bounds checking
   - Composable distributions (shift, scale, truncate, mixture)

2. **RNG System**:
   - Trait for Rng with methods: next_u32, next_u64, next_f32, next_f64, fill_bytes
   - Algorithms: PCG64, XorShift64*, SplitMix64, ChaCha8, ChaCha12, Philox
   - Seedable, stream-splitting for parallel workloads
   - Thread-local and global RNG management

3. **Statistics Module**:
   - Descriptive: mean, variance, std, skewness, kurtosis, min, max, median, quantiles, IQR, MAD
   - Correlation: Pearson, Spearman, Kendall
   - Hypothesis testing: t-test, KS test, chi-squared, Shapiro-Wilk
   - Online/streaming algorithms for large datasets

4. **Computation Kernel**:
   - Monte Carlo: sample paths, antithetic variates, control variates, importance sampling
   - Quasi-Monte Carlo: Sobol, Halton, Faure sequences
   - Analytical solvers for common payoff functions
   - Vectorized operations (SIMD-friendly data layouts)
   - Parallel execution with work-stealing

5. **API Design**:
   - Clean public API surface
   - Builder patterns for complex configurations
   - Error handling with detailed diagnostics
   - Serialization (serde) for distributions and RNG state

Return a detailed architecture document with module structure, key types, and integration points.
`, { label: 'core-design', phase: 'Design', effort: 'high' })

phase('Distributions')
const distributions = await agent(`
Implement the probability distribution module based on the design.

Create these files:
- src/distributions/mod.rs - module exports, Distribution trait
- src/distributions/continuous.rs - Normal, LogNormal, Beta, Gamma, Exponential, Uniform, Weibull, Pareto, StudentT, ChiSquared, F
- src/distributions/discrete.rs - Binomial, Poisson, NegativeBinomial, Geometric, Hypergeometric, Categorical
- src/distributions/composite.rs - Mixture, Truncated, Shifted, Scaled, Empirical
- src/distributions/params.rs - Parameter validation, bounds, constraints

Each distribution must implement:
- pdf(x) - probability density/mass function
- cdf(x) - cumulative distribution function  
- quantile(p) - inverse CDF (percentile)
- sample(rng) - random variate generation
- mean(), variance(), entropy() - moments
- fit(data) - MLE parameter estimation (where applicable)

Use special functions from statrs or implement: erf, gamma, beta, digamma, loggamma.
Validate all parameters at construction. Return detailed errors for invalid params.
`, { label: 'distributions-impl', phase: 'Distributions', effort: 'high' })

phase('RNG')
const rng = await agent(`
Implement the random number generation module.

Create these files:
- src/rng/mod.rs - Rng trait, thread_rng(), global_rng()
- src/rng/pcg.rs - PCG64 (default, fast, good quality)
- src/rng/xorshift.rs - XorShift64* (fast, minimal state)
- src/rng/splitmix.rs - SplitMix64 (good for seeding)
- src/rng/chacha.rs - ChaCha8/12 (cryptographic, parallelizable)
- src/rng/philox.rs - Philox (counter-based, parallelizable)
- src/rng/seed.rs - Seed generation, entropy sources
- src/rng/streams.rs - Stream splitting, independent sub-streams

Requirements:
- All RNGs implement the Rng trait
- Seedable from u64 or [u8; 32]
- next_u32, next_u64, next_f32, next_f64, fill_bytes
- jump(n) - advance state by n steps efficiently
- split() - create independent sub-stream
- Serde support for state serialization
- Benchmarks comparing throughput and quality
`, { label: 'rng-impl', phase: 'RNG', effort: 'high' })

phase('Statistics')
const statistics = await agent(`
Implement the statistics module.

Create these files:
- src/stats/descriptive.rs - mean, variance, std, skewness, kurtosis, min, max, median, quantiles (linear, midpoint, nearest), IQR, MAD, CV
- src/stats/correlation.rs - Pearson, Spearman (rank), Kendall tau, distance correlation
- src/stats/hypothesis.rs - t-test (1-sample, 2-sample, paired), KS test, chi-squared goodness-of-fit, Shapiro-Wilk normality, Anderson-Darling
- src/stats/online.rs - Welford algorithm, online quantiles (t-digest or KLL sketch), online correlation
- src/stats/robust.rs - Median absolute deviation, trimmed mean, Winsorized mean, Huber M-estimator
- src/stats/bootstrap.rs - Bootstrap confidence intervals (percentile, BCa, studentized)

All functions handle NaN/inf gracefully (skip or error).
Support both owned and borrowed slices.
Use generics over Float (f32/f64).
`, { label: 'stats-impl', phase: 'Statistics', effort: 'high' })

phase('Computation')
const computation = await agent(`
Implement the computation kernel for Monte Carlo and analytical methods.

Create these files:
- src/compute/monte_carlo.rs - MonteCarloEngine with: sample_paths, antithetic, control_variates, importance_sampling, stratified, latin_hypercube
- src/compute/quasi_monte_carlo.rs - Sobol sequences (direction numbers), Halton, Faure, scrambled Sobol (Owen)
- src/compute/analytical.rs - Black-Scholes, Bachelier, Asian (geometric/arithmetic), Barrier, Lookback, Binary/Digital, Cliquet
- src/compute/vectorized.rs - SIMD-friendly layouts, batch operations, fma utilization
- src/compute/parallel.rs - Rayon integration, work-stealing, chunk sizing, progress reporting
- src/compute/sensitivity.rs - Pathwise derivatives, likelihood ratio, adjoint/autodiff integration

Key types:
- SimulationConfig { n_paths, n_steps, rng, antithetic, control_variates, seed }
- SimulationResult { mean, std_err, variance, samples, percentiles, conf_int }
- PayoffFn trait for user-defined payoffs
- Greeks computation via pathwise/likelihood ratio

Support both single-threaded and parallel execution.
`, { label: 'compute-impl', phase: 'Computation', effort: 'high' })

phase('Testing')
const testing = await agent(`
Write comprehensive tests for the core engine.

Create these test files:
- tests/distributions_tests.rs - Property tests: pdf integrates to 1, cdf monotonic, quantile(cdf(x)) approx x, sample moments converge, parameter recovery
- tests/rng_tests.rs - TestU01 SmallCrush subset, dieharder basics, stream independence, jump/split correctness, serialization round-trip
- tests/stats_tests.rs - Compare against known values (R, SciPy), edge cases (NaN, inf, empty, single), online vs batch equivalence
- tests/compute_tests.rs - Monte Carlo convergence (1/sqrt(N)), analytical vs MC for known payoffs, Greeks finite-difference verification, QMC variance reduction
- tests/property_tests.rs - Proptest: distribution properties, statistical identities, numerical stability
- benches/benchmarks.rs - Criterion: distribution sampling, RNG throughput, stats functions, MC engine, QMC sequences

Numerical tolerances: 1e-10 for analytical, 1e-3 for MC (1M paths), relative error for moments.
Test all distribution parameter edge cases.
`, { label: 'testing-impl', phase: 'Testing', effort: 'high' })

const allResults = [design, distributions, rng, statistics, computation, testing].filter(Boolean)

log("Core engine workflow complete. " + allResults.length + "/6 phases succeeded.")

return { design, distributions, rng, statistics, computation, testing }