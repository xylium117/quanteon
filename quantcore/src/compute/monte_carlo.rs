//! Monte Carlo Simulation Engine
//!
//! This module provides a production-grade Monte Carlo simulation engine with
//! support for bounded batch processing, variance reduction techniques,
//! advanced sampling strategies, and statistically sound output.
//!
//! # Design Principles
//!
//! - **Bounded Execution**: Process samples in configurable batches to limit memory
//! - **Streaming Statistics**: Online moment computation (Welford) for numerical stability
//! - **Variance Reduction**: Antithetic, control variates, importance sampling, stratification
//! - **Sampling Strategies**: Standard MC, stratified, Latin hypercube
//! - **Reproducibility**: Deterministic streams via seeded RNG
//! - **Effective Sample Size**: Correctly tracks degrees of freedom for variance reduction
//!
//! # Module Structure
//!
//! - `config` - Simulation configuration (re-exported from parent)
//! - `engine` - Core MonteCarloEngine and batch processing
//! - `variance_reduction` - Variance reduction techniques
//! - `sampling` - Sampling strategies (stratified, Latin hypercube)
//! - `statistics` - Statistical output and confidence intervals
//! - `payoff` - Payoff function traits (re-exported from traits)

pub mod engine;
pub mod sampling;
pub mod statistics;
pub mod variance_reduction;

pub use engine::{
    EulerSimulator, MilsteinSimulator, MonteCarloEngine, PathSimulator, SimulationOutput,
};
pub use sampling::{
    LatinHypercubeSampler, QmcGenerator, QmcSequenceType, SamplingEngine, SamplingStrategy,
    StratifiedSampler,
};
pub use statistics::{
    BatchStatistics, ConvergenceDiagnostics, PercentileConfig, RunningStatistics,
    SimulationStatistics, SimulationSummary,
};
pub use variance_reduction::{
    AntitheticConfig, ControlVariateConfig, ImportanceProposalParams, ImportanceSampler,
    ImportanceSamplingConfig, StratificationConfig, Stratifier, VarianceReducer,
    VarianceReductionConfig, VarianceReductionMethod,
};

// Re-export core types from parent module
pub use crate::compute::config::{RngAlgorithm, SimulationConfig, SimulationResult};
pub use crate::compute::errors::{ComputeError, ComputeResult};
pub use crate::compute::rng::{create_parallel_streams, MasterRng, RngStream};
pub use crate::compute::traits::{PathPayoffFn, PayoffFn, SdeModel};
pub use crate::compute::utils::{KahanSum, OnlineMoments};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute::traits::SdeModel;

    // Simple GBM model for testing
    #[derive(Clone)]
    struct GbmModel {
        drift: f64,
        volatility: f64,
    }

    impl SdeModel for GbmModel {
        type State = f64;

        fn drift(&self, _t: f64, x: &f64) -> f64 {
            self.drift * x
        }

        fn diffusion(&self, _t: f64, x: &f64) -> f64 {
            self.volatility * x
        }

        fn dimension(&self) -> usize {
            1
        }

        fn is_diagonal_diffusion(&self) -> bool {
            true
        }
    }

    // European call payoff
    struct EuropeanCall {
        strike: f64,
    }

    impl PayoffFn<f64> for EuropeanCall {
        fn payoff(&self, state: &f64) -> f64 {
            (state - self.strike).max(0.0)
        }
    }

    #[test]
    fn test_monte_carlo_basic() {
        let config = SimulationConfig::new()
            .with_samples(10_000)
            .with_steps(1)
            .with_horizon(1.0)
            .with_seed(42)
            .with_batch_size(1000);

        let _model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let _payoff = EuropeanCall { strike: 100.0 };
        let engine = MonteCarloEngine::new(config);

        let result = engine.simulate(&model, &payoff, 100.0).unwrap();

        // Check basic properties
        assert!(result.mean > 0.0);
        assert!(result.std_error > 0.0);
        assert!(result.n_samples == 10_000);
        assert!(result.confidence_interval.contains(result.mean));
    }

    #[test]
    fn test_seed_reproducibility() {
        let config1 = SimulationConfig::new()
            .with_samples(5_000)
            .with_steps(10)
            .with_seed(12345);
        let config2 = SimulationConfig::new()
            .with_samples(5_000)
            .with_steps(10)
            .with_seed(12345);

        let _model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let _payoff = EuropeanCall { strike: 100.0 };

        let engine1 = MonteCarloEngine::new(config1);
        let engine2 = MonteCarloEngine::new(config2);

        let result1 = engine1.simulate(&model, &payoff, 100.0).unwrap();
        let result2 = engine2.simulate(&model, &payoff, 100.0).unwrap();

        assert_eq!(result1.mean, result2.mean);
        assert_eq!(result1.variance, result2.variance);
    }

    #[test]
    fn test_path_dependent_payoff() {
        struct AsianCall {
            strike: f64,
        }

        impl PathPayoffFn<f64> for AsianCall {
            fn path_payoff(&self, path: &[f64], _dt: f64) -> f64 {
                let avg = path.iter().sum::<f64>() / path.len() as f64;
                (avg - self.strike).max(0.0)
            }

            fn is_path_dependent(&self) -> bool {
                true
            }
        }

        let config = SimulationConfig::new()
            .with_samples(5_000)
            .with_steps(50)
            .with_horizon(1.0)
            .with_seed(42)
            .with_store_paths(true);

        let _model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let payoff = AsianCall { strike: 100.0 };
        let engine = MonteCarloEngine::new(config);

        let result = engine
            .simulate_path_dependent(&model, &payoff, 100.0)
            .unwrap();

        assert!(result.mean > 0.0);
        assert!(result.n_samples == 5_000);
    }

    #[test]
    #[should_panic(expected = "n_samples must be > 0")]
    fn test_zero_samples_error() {
        let config = SimulationConfig::new().with_samples(0);
        let _model = GbmModel {
            drift: 0.05,
            volatility: 0.2,
        };
        let _payoff = EuropeanCall { strike: 100.0 };
        let _engine = MonteCarloEngine::new(config);
    }
}
