//! Shared configuration and result structures for computation.

use crate::compute::errors::ComputeResult;
use crate::rng::{FromEntropy, Rng};
use core::fmt::Debug;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Configuration for Monte Carlo and quasi-Monte Carlo simulations.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub struct SimulationConfig {
    /// Number of simulation paths (sample size).
    ///
    /// For Monte Carlo, this directly controls accuracy (error ~ 1/√n).
    /// For QMC, this is the number of low-discrepancy points.
    /// Typical values: 10,000 - 10,000,000 depending on required precision.
    pub n_samples: usize,

    /// Number of time steps per path.
    ///
    /// Higher values capture more path detail but increase computation time.
    /// For European options, 1 step may suffice. For path-dependent options,
    /// use 50-1000+ steps depending on the payoff complexity.
    pub n_steps: usize,

    /// Time horizon (maturity) in years.
    pub time_horizon: f64,

    /// Random seed for reproducibility.
    ///
    /// If `None`, a random seed is generated from system entropy.
    /// Use a fixed seed for reproducible results and debugging.
    pub seed: Option<u64>,

    /// Random number generator algorithm to use.
    #[cfg_attr(feature = "serde", serde(default = "default_rng_algorithm"))]
    pub rng_algorithm: RngAlgorithm,

    /// Whether to use antithetic variates for variance reduction.
    #[cfg_attr(feature = "serde", serde(default))]
    pub antithetic: bool,

    /// Whether to use control variates (if available for the model).
    #[cfg_attr(feature = "serde", serde(default))]
    pub control_variates: bool,

    /// Whether to use importance sampling (if configured).
    #[cfg_attr(feature = "serde", serde(default))]
    pub importance_sampling: bool,

    /// Whether to use stratification.
    #[cfg_attr(feature = "serde", serde(default))]
    pub stratification: bool,

    /// Number of threads for parallel execution.
    ///
    /// If `None`, uses all available logical CPUs.
    /// Set to 1 for deterministic single-threaded execution.
    pub n_threads: Option<usize>,

    /// Batch size for processing samples in chunks.
    ///
    /// Larger batches reduce overhead but increase memory usage.
    /// Default: 10,000.
    #[cfg_attr(feature = "serde", serde(default = "default_batch_size"))]
    pub batch_size: usize,

    /// Whether to store full paths in memory (for path-dependent payoffs).
    ///
    /// If false, only terminal values are stored, reducing memory from
    /// O(n_samples * n_steps) to O(n_samples).
    #[cfg_attr(feature = "serde", serde(default))]
    pub store_paths: bool,

    /// Confidence level for confidence intervals (e.g., 0.95 for 95%).
    #[cfg_attr(feature = "serde", serde(default = "default_confidence"))]
    pub confidence_level: f64,

    /// Maximum allowed runtime in seconds (soft limit).
    #[cfg_attr(feature = "serde", serde(default))]
    pub max_runtime_secs: Option<f64>,

    /// Custom tags for tracking/identification.
    #[cfg_attr(feature = "serde", serde(default))]
    pub tags: std::collections::HashMap<String, String>,
}

#[cfg(feature = "serde")]
fn default_rng_algorithm() -> RngAlgorithm {
    RngAlgorithm::Pcg64
}

#[cfg(feature = "serde")]
fn default_batch_size() -> usize {
    10_000
}

#[cfg(feature = "serde")]
fn default_confidence() -> f64 {
    0.95
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            n_samples: 100_000,
            n_steps: 100,
            time_horizon: 1.0,
            seed: None,
            rng_algorithm: RngAlgorithm::Pcg64,
            antithetic: false,
            control_variates: false,
            importance_sampling: false,
            stratification: false,
            n_threads: None,
            batch_size: 10_000,
            store_paths: false,
            confidence_level: 0.95,
            max_runtime_secs: None,
            tags: std::collections::HashMap::new(),
        }
    }
}

impl SimulationConfig {
    /// Create a new configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the number of samples.
    pub fn with_samples(mut self, n: usize) -> Self {
        self.n_samples = n;
        self
    }

    /// Set the number of time steps.
    pub fn with_steps(mut self, n: usize) -> Self {
        self.n_steps = n;
        self
    }

    /// Set the time horizon.
    pub fn with_horizon(mut self, t: f64) -> Self {
        self.time_horizon = t;
        self
    }

    /// Set the random seed.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Set the RNG algorithm.
    pub fn with_rng(mut self, algorithm: RngAlgorithm) -> Self {
        self.rng_algorithm = algorithm;
        self
    }

    /// Enable antithetic variates.
    pub fn with_antithetic(mut self, enabled: bool) -> Self {
        self.antithetic = enabled;
        self
    }

    /// Enable control variates.
    pub fn with_control_variates(mut self, enabled: bool) -> Self {
        self.control_variates = enabled;
        self
    }

    /// Set the number of threads.
    pub fn with_threads(mut self, n: usize) -> Self {
        self.n_threads = Some(n);
        self
    }

    /// Set the batch size.
    pub fn with_batch_size(mut self, size: usize) -> Self {
        self.batch_size = size;
        self
    }

    /// Enable path storage.
    pub fn with_store_paths(mut self, store: bool) -> Self {
        self.store_paths = store;
        self
    }

    /// Set the confidence level.
    pub fn with_confidence(mut self, level: f64) -> Self {
        self.confidence_level = level;
        self
    }

    /// Set maximum runtime.
    pub fn with_max_runtime(mut self, secs: f64) -> Self {
        self.max_runtime_secs = Some(secs);
        self
    }

    /// Add a tag.
    pub fn with_tag(mut self, key: String, value: String) -> Self {
        self.tags.insert(key, value);
        self
    }

    /// Validate the configuration.
    pub fn validate(&self) -> ComputeResult<()> {
        if self.n_samples == 0 {
            return Err(crate::compute::errors::ComputeError::invalid_configuration(
                "n_samples must be > 0",
            ));
        }
        if self.n_steps == 0 {
            return Err(crate::compute::errors::ComputeError::invalid_configuration(
                "n_steps must be > 0",
            ));
        }
        if self.time_horizon <= 0.0 {
            return Err(crate::compute::errors::ComputeError::invalid_configuration(
                "time_horizon must be > 0",
            ));
        }
        if !(0.0..=1.0).contains(&self.confidence_level) {
            return Err(crate::compute::errors::ComputeError::invalid_configuration(
                "confidence_level must be in [0, 1]",
            ));
        }
        if self.batch_size == 0 {
            return Err(crate::compute::errors::ComputeError::invalid_configuration(
                "batch_size must be > 0",
            ));
        }
        Ok(())
    }

    /// Get the time step size (dt).
    pub fn dt(&self) -> f64 {
        self.time_horizon / self.n_steps as f64
    }

    /// Get the effective number of threads.
    pub fn effective_threads(&self) -> usize {
        self.n_threads.unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        })
    }
}

/// Random number generator algorithms available for simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum RngAlgorithm {
    /// PCG64 - Fast, good quality, 128-bit state (default).
    Pcg64,
    /// XorShift64* - Very fast, 64-bit state.
    XorShift64Star,
    /// SplitMix64 - Fast, good for seeding.
    SplitMix64,
    /// ChaCha8 - Cryptographic, 256-bit state, parallelizable.
    ChaCha8,
    /// ChaCha12 - Cryptographic, higher security margin.
    ChaCha12,
    /// Philox4x32 - Counter-based, excellent for parallel, 256-bit state.
    Philox4x32,
    /// Philox4x64 - Counter-based, 256-bit state, 64-bit output.
    Philox4x64,
}

impl RngAlgorithm {
    /// Create an RngCore instance from this algorithm with a seed.
    pub fn create_rng_core(&self, seed: u64) -> Box<dyn crate::compute::rng::RngCore> {
        match self {
            RngAlgorithm::Pcg64 => Box::new(crate::rng::Pcg64::seed_from_u64(seed)),
            RngAlgorithm::XorShift64Star => {
                Box::new(crate::rng::XorShift64Star::seed_from_u64(seed))
            }
            RngAlgorithm::SplitMix64 => Box::new(crate::rng::SplitMix64::seed_from_u64(seed)),
            RngAlgorithm::ChaCha8 => Box::new(crate::rng::ChaCha8::seed_from_u64(seed)),
            RngAlgorithm::ChaCha12 => Box::new(crate::rng::ChaCha12::seed_from_u64(seed)),
            RngAlgorithm::Philox4x32 => Box::new(crate::rng::Philox4x32::seed_from_u64(seed)),
            RngAlgorithm::Philox4x64 => Box::new(crate::rng::Philox4x64::seed_from_u64(seed)),
        }
    }

    /// Create an RngCore instance from this algorithm with system entropy.
    pub fn create_rng_core_from_entropy(&self) -> Box<dyn crate::compute::rng::RngCore> {
        match self {
            RngAlgorithm::Pcg64 => Box::new(crate::rng::Pcg64::from_entropy()),
            RngAlgorithm::XorShift64Star => Box::new(crate::rng::XorShift64Star::from_entropy()),
            RngAlgorithm::SplitMix64 => Box::new(crate::rng::SplitMix64::from_entropy()),
            RngAlgorithm::ChaCha8 => Box::new(crate::rng::ChaCha8::from_entropy()),
            RngAlgorithm::ChaCha12 => Box::new(crate::rng::ChaCha12::from_entropy()),
            RngAlgorithm::Philox4x32 => Box::new(crate::rng::Philox4x32::from_entropy()),
            RngAlgorithm::Philox4x64 => Box::new(crate::rng::Philox4x64::from_entropy()),
        }
    }

    /// Get the algorithm name.
    pub fn name(&self) -> &'static str {
        match self {
            RngAlgorithm::Pcg64 => "PCG64",
            RngAlgorithm::XorShift64Star => "XorShift64*",
            RngAlgorithm::SplitMix64 => "SplitMix64",
            RngAlgorithm::ChaCha8 => "ChaCha8",
            RngAlgorithm::ChaCha12 => "ChaCha12",
            RngAlgorithm::Philox4x32 => "Philox4x32",
            RngAlgorithm::Philox4x64 => "Philox4x64",
        }
    }
}

/// Result of a Monte Carlo simulation.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub struct SimulationResult {
    /// The estimated value (mean of payoffs).
    pub mean: f64,

    /// Standard error of the mean.
    pub std_error: f64,

    /// Sample variance of the payoffs.
    pub variance: f64,

    /// Sample standard deviation.
    pub std_dev: f64,

    /// Confidence interval for the mean.
    pub confidence_interval: ConfidenceInterval,

    /// Number of samples used.
    pub n_samples: usize,

    /// Number of time steps per path.
    pub n_steps: usize,

    /// Time taken for simulation (seconds).
    pub elapsed_secs: f64,

    /// Random seed used (for reproducibility).
    pub seed: u64,

    /// RNG algorithm used.
    pub rng_algorithm: RngAlgorithm,

    /// Whether antithetic variates were used.
    pub antithetic: bool,

    /// Sample skewness (if computed).
    #[cfg_attr(feature = "serde", serde(default))]
    pub skewness: Option<f64>,

    /// Sample excess kurtosis (if computed).
    #[cfg_attr(feature = "serde", serde(default))]
    pub kurtosis: Option<f64>,

    /// Effective sample size (for variance reduction techniques).
    #[cfg_attr(feature = "serde", serde(default))]
    pub effective_sample_size: Option<usize>,

    /// Variance reduction factor (ratio of naive variance to actual variance).
    #[cfg_attr(feature = "serde", serde(default))]
    pub variance_reduction_factor: Option<f64>,

    /// Additional metrics.
    #[cfg_attr(feature = "serde", serde(default))]
    pub metrics: std::collections::HashMap<String, f64>,
}

impl SimulationResult {
    /// Create a new simulation result.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mean: f64,
        std_error: f64,
        variance: f64,
        n_samples: usize,
        n_steps: usize,
        elapsed_secs: f64,
        seed: u64,
        rng_algorithm: RngAlgorithm,
        antithetic: bool,
        confidence_level: f64,
    ) -> Self {
        let std_dev = variance.sqrt();
        let confidence_interval =
            ConfidenceInterval::new(mean, std_error, n_samples, confidence_level);

        Self {
            mean,
            std_error,
            variance,
            std_dev,
            confidence_interval,
            n_samples,
            n_steps,
            elapsed_secs,
            seed,
            rng_algorithm,
            antithetic,
            skewness: None,
            kurtosis: None,
            effective_sample_size: None,
            variance_reduction_factor: None,
            metrics: std::collections::HashMap::new(),
        }
    }

    /// Get the relative error (std_error / |mean|).
    pub fn relative_error(&self) -> Option<f64> {
        if self.mean.abs() > 1e-15 {
            Some(self.std_error / self.mean.abs())
        } else {
            None
        }
    }

    /// Get the coefficient of variation (std_dev / |mean|).
    pub fn coefficient_of_variation(&self) -> Option<f64> {
        if self.mean.abs() > 1e-15 {
            Some(self.std_dev / self.mean.abs())
        } else {
            None
        }
    }

    /// Add a custom metric.
    pub fn with_metric(mut self, key: String, value: f64) -> Self {
        self.metrics.insert(key, value);
        self
    }

    /// Set skewness.
    pub fn with_skewness(mut self, skew: f64) -> Self {
        self.skewness = Some(skew);
        self
    }

    /// Set kurtosis.
    pub fn with_kurtosis(mut self, kurt: f64) -> Self {
        self.kurtosis = Some(kurt);
        self
    }

    /// Set effective sample size.
    pub fn with_effective_sample_size(mut self, ess: usize) -> Self {
        self.effective_sample_size = Some(ess);
        self
    }

    /// Set variance reduction factor.
    pub fn with_variance_reduction_factor(mut self, vrf: f64) -> Self {
        self.variance_reduction_factor = Some(vrf);
        self
    }
}

/// Confidence interval for a mean estimate.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub struct ConfidenceInterval {
    /// Lower bound of the interval.
    pub lower: f64,

    /// Upper bound of the interval.
    pub upper: f64,

    /// Confidence level (e.g., 0.95 for 95%).
    pub level: f64,

    /// Half-width of the interval (margin of error).
    pub margin: f64,
}

impl ConfidenceInterval {
    /// Create a new confidence interval using the normal approximation.
    ///
    /// For large n_samples, this is appropriate by the Central Limit Theorem.
    /// For small samples, consider using Student's t-distribution.
    pub fn new(mean: f64, std_error: f64, _n_samples: usize, level: f64) -> Self {
        // Use z-score for normal approximation
        // For 95%: 1.96, for 99%: 2.576, for 90%: 1.645
        let z = match level {
            l if (l - 0.90).abs() < 1e-10 => 1.645,
            l if (l - 0.95).abs() < 1e-10 => 1.96,
            l if (l - 0.99).abs() < 1e-10 => 2.576,
            l if (l - 0.999).abs() < 1e-10 => 3.291,
            _ => {
                // Approximate inverse normal CDF for other levels
                // Using rational approximation
                let p = (1.0 + level) / 2.0;
                Self::normal_quantile(p)
            }
        };

        let margin = z * std_error;
        Self {
            lower: mean - margin,
            upper: mean + margin,
            level,
            margin,
        }
    }

    /// Create a confidence interval using Student's t-distribution.
    pub fn new_t(mean: f64, std_error: f64, n_samples: usize, level: f64) -> Self {
        let dof = n_samples as f64 - 1.0;
        let t = Self::student_t_quantile((1.0 + level) / 2.0, dof);
        let margin = t * std_error;
        Self {
            lower: mean - margin,
            upper: mean + margin,
            level,
            margin,
        }
    }

    /// Check if a value is within the confidence interval.
    pub fn contains(&self, value: f64) -> bool {
        value >= self.lower && value <= self.upper
    }

    /// Get the width of the interval.
    pub fn width(&self) -> f64 {
        self.upper - self.lower
    }

    /// Relative width (width / |mean|).
    pub fn relative_width(&self, mean: f64) -> Option<f64> {
        if mean.abs() > 1e-15 {
            Some(self.width() / mean.abs())
        } else {
            None
        }
    }

    /// Approximate inverse normal CDF (quantile function).
    fn normal_quantile(p: f64) -> f64 {
        // Abramowitz and Stegun approximation
        assert!(p > 0.0 && p < 1.0);
        let q = p - 0.5;

        if q.abs() < 0.425 {
            let r = q * q;
            q * (((((2.515517 + 0.802853 * r) * r + 1.432788) * r + 1.821256) * r + 1.330274) * r
                + 1.0)
                / (((((1.432788 * r + 1.821256) * r + 1.330274) * r + 1.0) * r) + 1.0)
        } else {
            let r = (if q > 0.0 { 1.0 - p } else { p }).ln().sqrt();
            let r = if r <= 5.0 { r - 1.6 } else { r - 5.0 };
            let val =
                (((((7.745450 + 0.322467 * r) * r + 0.452444) * r + 0.146823) * r + 0.019839) * r
                    + 1.0)
                    / (((((0.322467 * r + 0.452444) * r + 0.146823) * r + 0.019839) * r + 1.0) * r
                        + 1.0);
            if q < 0.0 {
                -val
            } else {
                val
            }
        }
    }

    /// Approximate Student's t quantile using normal approximation with correction.
    fn student_t_quantile(p: f64, dof: f64) -> f64 {
        if dof > 100.0 {
            return Self::normal_quantile(p);
        }
        // Hill's approximation for t-distribution
        let z = Self::normal_quantile(p);
        let z2 = z * z;
        let z4 = z2 * z2;
        let d1 = 1.0 / dof;
        let d2 = d1 * d1;
        z + (z2 + 1.0) * z * d1 / 4.0
            + (5.0 * z4 + 16.0 * z2 + 3.0) * z * d2 / 96.0
            + (3.0 * z4 + 19.0 * z2 + 17.0) * z * d2 * d1 / 384.0
    }
}

/// Greeks (sensitivities) computed via Monte Carlo.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub struct Greeks {
    /// Delta (∂V/∂S) - sensitivity to underlying price.
    pub delta: Option<f64>,

    /// Gamma (∂²V/∂S²) - second-order price sensitivity.
    pub gamma: Option<f64>,

    /// Vega (∂V/∂σ) - sensitivity to volatility.
    pub vega: Option<f64>,

    /// Theta (∂V/∂t) - sensitivity to time decay.
    pub theta: Option<f64>,

    /// Rho (∂V/∂r) - sensitivity to interest rate.
    pub rho: Option<f64>,

    /// Cross-gamma / correlation sensitivities for multi-asset.
    #[cfg_attr(feature = "serde", serde(default))]
    pub cross_gamma: Vec<f64>,

    /// Higher-order Greeks (Vomma, Vanna, etc.).
    #[cfg_attr(feature = "serde", serde(default))]
    pub higher_order: std::collections::HashMap<String, f64>,

    /// Standard errors for each Greek (if computed via pathwise/biasing).
    #[cfg_attr(feature = "serde", serde(default))]
    pub std_errors: std::collections::HashMap<String, f64>,
}

impl Greeks {
    /// Create an empty Greeks struct.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set delta.
    pub fn with_delta(mut self, delta: f64) -> Self {
        self.delta = Some(delta);
        self
    }

    /// Set gamma.
    pub fn with_gamma(mut self, gamma: f64) -> Self {
        self.gamma = Some(gamma);
        self
    }

    /// Set vega.
    pub fn with_vega(mut self, vega: f64) -> Self {
        self.vega = Some(vega);
        self
    }

    /// Set theta.
    pub fn with_theta(mut self, theta: f64) -> Self {
        self.theta = Some(theta);
        self
    }

    /// Set rho.
    pub fn with_rho(mut self, rho: f64) -> Self {
        self.rho = Some(rho);
        self
    }

    /// Set a higher-order Greek.
    pub fn with_higher_order(mut self, name: String, value: f64) -> Self {
        self.higher_order.insert(name, value);
        self
    }

    /// Set standard error for a Greek.
    pub fn with_std_error(mut self, name: String, se: f64) -> Self {
        self.std_errors.insert(name, se);
        self
    }

    /// Check if any Greeks are present.
    pub fn is_empty(&self) -> bool {
        self.delta.is_none()
            && self.gamma.is_none()
            && self.vega.is_none()
            && self.theta.is_none()
            && self.rho.is_none()
            && self.cross_gamma.is_empty()
            && self.higher_order.is_empty()
    }
}

/// Progress reporting for long-running simulations.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub struct Progress {
    /// Samples completed so far.
    pub completed: usize,

    /// Total samples to run.
    pub total: usize,

    /// Fraction complete (0.0 to 1.0).
    pub fraction: f64,

    /// Estimated time remaining (seconds).
    pub eta_secs: Option<f64>,

    /// Current throughput (samples/second).
    pub throughput: Option<f64>,

    /// Current running mean (if available).
    pub running_mean: Option<f64>,

    /// Current running standard error (if available).
    pub running_std_error: Option<f64>,

    /// Elapsed time so far (seconds).
    pub elapsed_secs: f64,
}

impl Progress {
    /// Create a new progress update.
    pub fn new(completed: usize, total: usize, elapsed_secs: f64) -> Self {
        let fraction = if total > 0 {
            completed as f64 / total as f64
        } else {
            0.0
        };

        let throughput = if elapsed_secs > 0.0 {
            Some(completed as f64 / elapsed_secs)
        } else {
            None
        };

        let eta_secs = if let Some(tp) = throughput {
            if tp > 0.0 && completed < total {
                Some((total - completed) as f64 / tp)
            } else {
                None
            }
        } else {
            None
        };

        Self {
            completed,
            total,
            fraction,
            eta_secs,
            throughput,
            running_mean: None,
            running_std_error: None,
            elapsed_secs,
        }
    }

    /// Set the running mean.
    pub fn with_running_mean(mut self, mean: f64) -> Self {
        self.running_mean = Some(mean);
        self
    }

    /// Set the running standard error.
    pub fn with_running_std_error(mut self, se: f64) -> Self {
        self.running_std_error = Some(se);
        self
    }

    /// Check if simulation is complete.
    pub fn is_complete(&self) -> bool {
        self.completed >= self.total
    }

    /// Get percentage complete.
    pub fn percentage(&self) -> f64 {
        self.fraction * 100.0
    }
}

/// Callback type for progress reporting.
pub type ProgressCallback = Box<dyn Fn(&Progress) + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = SimulationConfig::default();
        assert_eq!(config.n_samples, 100_000);
        assert_eq!(config.n_steps, 100);
        assert_eq!(config.confidence_level, 0.95);
    }

    #[test]
    fn test_config_builder() {
        let config = SimulationConfig::new()
            .with_samples(50_000)
            .with_steps(50)
            .with_seed(42)
            .with_threads(4);
        assert_eq!(config.n_samples, 50_000);
        assert_eq!(config.n_steps, 50);
        assert_eq!(config.seed, Some(42));
        assert_eq!(config.n_threads, Some(4));
    }

    #[test]
    fn test_config_validate() {
        let mut config = SimulationConfig::new();
        assert!(config.validate().is_ok());

        config.n_samples = 0;
        assert!(config.validate().is_err());

        config.n_samples = 100;
        config.n_steps = 0;
        assert!(config.validate().is_err());

        config.n_steps = 10;
        config.time_horizon = -1.0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_confidence_interval() {
        let ci = ConfidenceInterval::new(100.0, 1.0, 10000, 0.95);
        assert!((ci.lower - 98.04).abs() < 0.01);
        assert!((ci.upper - 101.96).abs() < 0.01);
        assert!(ci.contains(100.0));
        assert!(!ci.contains(97.0));
    }

    #[test]
    fn test_greeks() {
        let greeks = Greeks::new()
            .with_delta(0.5)
            .with_gamma(0.02)
            .with_vega(15.0);
        assert_eq!(greeks.delta, Some(0.5));
        assert_eq!(greeks.gamma, Some(0.02));
        assert_eq!(greeks.vega, Some(15.0));
        assert!(!greeks.is_empty());
    }

    #[test]
    fn test_progress() {
        let progress = Progress::new(5000, 10000, 2.5);
        assert_eq!(progress.completed, 5000);
        assert_eq!(progress.total, 10000);
        assert_eq!(progress.fraction, 0.5);
        assert_eq!(progress.percentage(), 50.0);
        assert!(progress.throughput.is_some());
    }
}
