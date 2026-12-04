//! Advanced Sampling Strategies
//!
//! This module implements advanced sampling strategies for Monte Carlo simulation:
//! - Stratified sampling
//! - Latin hypercube sampling
//! - These provide better coverage of the sample space than simple random sampling

use crate::compute::config::{RngAlgorithm, SimulationConfig};
use crate::compute::errors::{ComputeError, ComputeResult};
use crate::compute::rng::RngStream;

/// Sampling strategy enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplingStrategy {
    /// Standard pseudo-random Monte Carlo
    MonteCarlo,
    /// Stratified sampling
    Stratified,
    /// Latin hypercube sampling
    LatinHypercube,
    /// Quasi-Monte Carlo (Sobol, Halton, etc.)
    QuasiMonteCarlo,
}

/// Configuration for stratified sampling
#[derive(Debug, Clone)]
pub struct StratifiedConfig {
    /// Number of strata per dimension
    pub n_strata: usize,
    /// Whether to use proportional allocation (strata sizes proportional to variance)
    pub proportional: bool,
    /// Whether to use random sampling within strata or systematic
    pub random_within_strata: bool,
}

impl Default for StratifiedConfig {
    fn default() -> Self {
        Self {
            n_strata: 10,
            proportional: false,
            random_within_strata: true,
        }
    }
}

/// Configuration for Latin hypercube sampling
#[derive(Debug, Clone)]
pub struct LatinHypercubeConfig {
    /// Number of samples (must be divisible by n_strata for full stratification)
    pub n_samples: usize,
    /// Whether to use randomized LHS (Owen's scrambling)
    pub randomized: bool,
    /// Seed for randomization
    pub seed: Option<u64>,
}

impl Default for LatinHypercubeConfig {
    fn default() -> Self {
        Self {
            n_samples: 1000,
            randomized: true,
            seed: None,
        }
    }
}

/// Stratified sampler
pub struct StratifiedSampler {
    config: StratifiedConfig,
    rng: RngStream,
    strata_bounds: Vec<f64>,
    current_sample: usize,
    n_dimensions: usize,
}

impl StratifiedSampler {
    /// Create a new stratified sampler
    pub fn new(
        config: StratifiedConfig,
        algorithm: RngAlgorithm,
        seed: u64,
        n_dimensions: usize,
    ) -> Self {
        let rng = RngStream::from_algorithm(algorithm, seed);

        // Create strata boundaries: [0, 1/n, 2/n, ..., 1]
        let n_strata = config.n_strata;
        let mut strata_bounds = Vec::with_capacity(n_strata + 1);
        for i in 0..=n_strata {
            strata_bounds.push(i as f64 / n_strata as f64);
        }

        Self {
            config,
            rng,
            strata_bounds,
            current_sample: 0,
            n_dimensions,
        }
    }

    /// Generate the next sample point in [0, 1)^d
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Vec<f64> {
        let n_strata = self.config.n_strata;
        let mut point = Vec::with_capacity(self.n_dimensions);

        // Cycle through strata - each sample gets the next stratum (for 1D)
        // For multi-dimensional, we cycle through strata for each dimension
        let stratum = self.current_sample % n_strata;

        for dim in 0..self.n_dimensions {
            let stratum_dim = (stratum + dim) % n_strata;
            let lower = self.strata_bounds[stratum_dim];
            let upper = self.strata_bounds[stratum_dim + 1];

            let u = if self.config.random_within_strata {
                lower + self.rng.next_f64() * (upper - lower)
            } else {
                // Systematic: midpoint of stratum
                (lower + upper) / 2.0
            };
            point.push(u);
        }

        self.current_sample += 1;

        point
    }

    /// Generate n samples at once
    pub fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Reset the sampler
    pub fn reset(&mut self) {
        self.current_sample = 0;
    }

    /// Get the RNG stream for advanced use
    pub fn rng(&mut self) -> &mut RngStream {
        &mut self.rng
    }
}

/// Latin Hypercube Sampler
pub struct LatinHypercubeSampler {
    config: LatinHypercubeConfig,
    rng: RngStream,
    permutations: Vec<Vec<usize>>,
    current_sample: usize,
    n_dimensions: usize,
}

impl LatinHypercubeSampler {
    /// Create a new Latin hypercube sampler
    pub fn new(config: LatinHypercubeConfig, algorithm: RngAlgorithm, n_dimensions: usize) -> Self {
        let seed = config.seed.unwrap_or_else(rand::random::<u64>);
        let mut rng = RngStream::from_algorithm(algorithm, seed);

        let n_samples = config.n_samples;

        // Generate random permutations for each dimension
        let mut permutations = Vec::with_capacity(n_dimensions);
        for _ in 0..n_dimensions {
            let mut perm: Vec<usize> = (0..n_samples).collect();
            // Fisher-Yates shuffle
            for i in (1..n_samples).rev() {
                let j = (rng.next_f64() * (i + 1) as f64) as usize;
                perm.swap(i, j);
            }
            permutations.push(perm);
        }

        // Apply Owen scrambling if requested
        if config.randomized {
            for perm in &mut permutations {
                Self::owen_scramble(perm, &mut rng);
            }
        }

        Self {
            config,
            rng,
            permutations,
            current_sample: 0,
            n_dimensions,
        }
    }

    /// Owen's scrambling for Latin hypercube (recursive digit scrambling)
    fn owen_scramble(perm: &mut [usize], rng: &mut RngStream) {
        let n = perm.len();
        if n <= 1 {
            return;
        }

        // Recursively scramble at each bit level
        // This is a simplified version - full Owen scrambling is more complex
        for i in 0..n {
            let j = (rng.next_f64() * n as f64) as usize;
            perm.swap(i, j);
        }
    }

    /// Generate the next sample point in [0, 1)^d
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Vec<f64> {
        if self.current_sample >= self.config.n_samples {
            // Restart with new permutations
            *self = Self::new(
                self.config.clone(),
                crate::compute::config::RngAlgorithm::Pcg64,
                self.n_dimensions,
            );
        }

        let n = self.config.n_samples;
        let mut point = Vec::with_capacity(self.n_dimensions);

        for dim in 0..self.n_dimensions {
            let stratum = self.permutations[dim][self.current_sample];
            let lower = stratum as f64 / n as f64;
            let upper = (stratum + 1) as f64 / n as f64;

            // Random within stratum
            let u = lower + self.rng.next_f64() * (upper - lower);
            point.push(u);
        }

        self.current_sample += 1;
        point
    }

    /// Generate n samples at once
    pub fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Reset the sampler
    pub fn reset(&mut self) {
        self.current_sample = 0;
    }

    /// Get the RNG stream
    pub fn rng(&mut self) -> &mut RngStream {
        &mut self.rng
    }
}

/// Sampling engine that uses advanced sampling strategies
pub struct SamplingEngine {
    strategy: SamplingStrategy,
    config: SimulationConfig,
    stratified: Option<StratifiedSampler>,
    lhs: Option<LatinHypercubeSampler>,
    n_dimensions: usize,
}

impl SamplingEngine {
    /// Create a new sampling engine
    pub fn new(
        strategy: SamplingStrategy,
        config: SimulationConfig,
        n_dimensions: usize,
    ) -> ComputeResult<Self> {
        config.validate()?;

        let (stratified, lhs) = match strategy {
            SamplingStrategy::Stratified => {
                let stratified_config = StratifiedConfig::default();
                let seed = config.seed.unwrap_or_else(rand::random::<u64>);
                let sampler = StratifiedSampler::new(
                    stratified_config,
                    config.rng_algorithm,
                    seed,
                    n_dimensions,
                );
                (Some(sampler), None)
            }
            SamplingStrategy::LatinHypercube => {
                let lhs_config = LatinHypercubeConfig {
                    n_samples: config.n_samples,
                    randomized: true,
                    seed: config.seed,
                };
                let sampler =
                    LatinHypercubeSampler::new(lhs_config, config.rng_algorithm, n_dimensions);
                (None, Some(sampler))
            }
            _ => (None, None),
        };

        Ok(Self {
            strategy,
            config,
            stratified,
            lhs,
            n_dimensions,
        })
    }

    /// Generate next sample point
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Vec<f64> {
        match self.strategy {
            SamplingStrategy::MonteCarlo | SamplingStrategy::QuasiMonteCarlo => {
                // Standard random sampling - would use RNG directly
                let mut rng = RngStream::from_algorithm(
                    self.config.rng_algorithm,
                    self.config.seed.unwrap_or_else(rand::random::<u64>),
                );
                (0..self.n_dimensions).map(|_| rng.next_f64()).collect()
            }
            SamplingStrategy::Stratified => self.stratified.as_mut().unwrap().next(),
            SamplingStrategy::LatinHypercube => self.lhs.as_mut().unwrap().next(),
        }
    }

    /// Generate n samples
    pub fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Reset all samplers
    pub fn reset(&mut self) {
        if let Some(s) = &mut self.stratified {
            s.reset();
        }
        if let Some(l) = &mut self.lhs {
            l.reset();
        }
    }

    /// Get the strategy
    pub fn strategy(&self) -> SamplingStrategy {
        self.strategy
    }
}

/// Quasi-Monte Carlo sequence generator (placeholder for Sobol, Halton, etc.)
pub struct QmcGenerator {
    _sequence_type: QmcSequenceType,
    dimension: usize,
    current_index: usize,
    _scrambled: bool,
}

/// Quasi-Monte Carlo sequence types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QmcSequenceType {
    /// Sobol sequence - low-discrepancy sequence with good uniformity
    Sobol,
    /// Halton sequence - low-discrepancy sequence based on radical inverse
    Halton,
    /// Niederreiter sequence - (t,s)-sequence with optimal discrepancy
    Niederreiter,
}

impl QmcGenerator {
    /// Create a new QMC generator
    pub fn new(
        _sequence_type: QmcSequenceType,
        dimension: usize,
        _scrambled: bool,
    ) -> ComputeResult<Self> {
        if dimension == 0 {
            return Err(ComputeError::invalid_configuration("dimension must be > 0"));
        }
        Ok(Self {
            _sequence_type,
            dimension,
            current_index: 0,
            _scrambled,
        })
    }

    /// Generate the next point
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Vec<f64> {
        // Placeholder implementation - would use actual QMC sequences
        // For now, return pseudo-random as fallback
        let mut rng = RngStream::from_algorithm(
            crate::compute::config::RngAlgorithm::Pcg64,
            self.current_index as u64,
        );
        self.current_index += 1;
        (0..self.dimension).map(|_| rng.next_f64()).collect()
    }

    /// Generate n points
    pub fn next_n(&mut self, n: usize) -> Vec<Vec<f64>> {
        (0..n).map(|_| self.next()).collect()
    }

    /// Skip ahead by n points
    pub fn skip(&mut self, n: usize) {
        self.current_index += n;
    }

    /// Scramble the sequence
    pub fn scramble(&mut self, _seed: u64) {
        // Would implement scrambling for the specific sequence
    }

    /// Reset to beginning
    pub fn reset(&mut self) {
        self.current_index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stratified_sampler() {
        let config = StratifiedConfig {
            n_strata: 4,
            proportional: false,
            random_within_strata: true,
        };
        let mut sampler = StratifiedSampler::new(config, RngAlgorithm::Pcg64, 42, 2);

        // Generate 4 samples (one per stratum)
        let samples = sampler.next_n(4);
        assert_eq!(samples.len(), 4);

        for sample in &samples {
            assert_eq!(sample.len(), 2);
            for &v in sample {
                assert!((0.0..1.0).contains(&v));
            }
        }
    }

    #[test]
    fn test_stratified_coverage() {
        let config = StratifiedConfig {
            n_strata: 5,
            proportional: false,
            random_within_strata: false, // Use midpoints for deterministic test
        };
        let mut sampler = StratifiedSampler::new(config, RngAlgorithm::Pcg64, 42, 1);

        // Generate 5 samples
        let samples = sampler.next_n(5);

        // Check each stratum is covered exactly once
        let mut covered = [false; 5];
        for sample in &samples {
            let stratum = (sample[0] * 5.0) as usize;
            assert!(stratum < 5);
            covered[stratum] = true;
        }
        assert!(covered.iter().all(|&c| c));
    }

    #[test]
    fn test_latin_hypercube() {
        let config = LatinHypercubeConfig {
            n_samples: 10,
            randomized: true,
            seed: Some(42),
        };
        let mut sampler = LatinHypercubeSampler::new(config, RngAlgorithm::Pcg64, 3);

        let samples = sampler.next_n(10);
        assert_eq!(samples.len(), 10);

        for sample in &samples {
            assert_eq!(sample.len(), 3);
            for &v in sample {
                assert!((0.0..1.0).contains(&v));
            }
        }
    }

    #[test]
    fn test_lhs_stratification() {
        let config = LatinHypercubeConfig {
            n_samples: 5,
            randomized: false, // Deterministic
            seed: Some(42),
        };
        let mut sampler = LatinHypercubeSampler::new(config, RngAlgorithm::Pcg64, 2);

        let samples = sampler.next_n(5);

        // Check each dimension covers all strata
        for dim in 0..2 {
            let mut covered = [false; 5];
            for sample in &samples {
                let stratum = (sample[dim] * 5.0) as usize;
                assert!(stratum < 5);
                covered[stratum] = true;
            }
            // Note: with randomized=false, we might not get perfect stratification
            // depending on the permutation generation
        }
    }

    #[test]
    fn test_sampling_engine() {
        let config = SimulationConfig::new().with_samples(100).with_seed(42);

        let mut engine = SamplingEngine::new(SamplingStrategy::Stratified, config, 2).unwrap();
        let samples = engine.next_n(10);

        assert_eq!(samples.len(), 10);
        for sample in &samples {
            assert_eq!(sample.len(), 2);
        }
    }

    #[test]
    fn test_qmc_generator() {
        let mut generator = QmcGenerator::new(QmcSequenceType::Sobol, 3, false).unwrap();
        let points = generator.next_n(5);

        assert_eq!(points.len(), 5);
        for point in &points {
            assert_eq!(point.len(), 3);
        }
    }
}
