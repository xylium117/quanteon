//! Shared Computation Infrastructure
//!
//! This module provides the core infrastructure for Monte Carlo simulation,
//! quasi-Monte Carlo, and other numerical computation methods used across
//! the Quanteon quantitative finance library.
//!
//! # Module Structure
//!
//! - `traits` - Core traits for payoffs, sequences, and simulation methods
//! - `config` - Configuration and result structures
//! - `errors` - Error types for computation operations
//! - `rng` - RNG abstraction layer with independent streams
//! - `utils` - Numerical utilities for stable computation
//!
//! # Example
//!
//! ```rust
//! use quantcore::compute::{SimulationConfig, SimulationResult, RngAlgorithm, create_parallel_streams};
//!
//! // Configure a simulation
//! let config = SimulationConfig::new()
//!     .with_samples(100_000)
//!     .with_steps(100)
//!     .with_seed(42);
//!
//! // Create parallel RNG streams
//! let streams = create_parallel_streams(RngAlgorithm::Pcg64, 42, 4);
//! assert_eq!(streams.len(), 4);
//! ```

pub mod aad;
pub mod analytical;
pub mod asian;
pub mod barrier;
pub mod cliquet;
pub mod cluster;
pub mod config;
pub mod errors;
pub mod european;
pub mod gpu;
pub mod lookback_binary;
pub mod monte_carlo;
pub mod rng;
pub mod sde;
pub mod traits;
pub mod utils;

// Re-export core types
pub use traits::{
    ControlVariate, ImportanceSampling, PathPayoffFn, PayoffFn, QmcSequence, RandomSequence,
    SdeModel, SimulationMethod, Stratification, VarianceReduction,
};

pub use config::{
    ConfidenceInterval, Greeks, Progress, ProgressCallback, RngAlgorithm, SimulationConfig,
    SimulationResult,
};

pub use errors::{ComputeError, ComputeResult};

pub use rng::{
    create_parallel_streams, generate_sequence, generate_sequence_u64, MasterRng, RngStream,
    SharedRng,
};

pub use utils::{
    add_assign, approx_eq, box_muller, clamp, dot, expm1, expm1_over_x, hadamard, is_pow2, log1p,
    log_softmax, log_sum_exp, log_sum_exp_weighted, marsaglia_polar, next_pow2, norm_l1, norm_l2,
    normalize, normalize_l2, percentile, percentiles, rel_diff, safe_div, safe_ln, safe_sqrt,
    scale, softmax, validate_dimension, validate_finite, validate_non_empty, validate_non_negative,
    validate_positive, validate_probability, ziggurat_normal, KahanSum, OnlineMoments,
};

pub use monte_carlo::{
    AntitheticConfig, BatchStatistics, ControlVariateConfig, ConvergenceDiagnostics,
    EulerSimulator, ImportanceProposalParams, ImportanceSampler, ImportanceSamplingConfig,
    LatinHypercubeSampler, MilsteinSimulator, MonteCarloEngine, PercentileConfig, QmcGenerator,
    QmcSequenceType, RunningStatistics, SamplingEngine, SamplingStrategy, SimulationOutput,
    SimulationStatistics, SimulationSummary, StratificationConfig, StratifiedSampler, Stratifier,
    VarianceReducer, VarianceReductionConfig, VarianceReductionMethod,
};

/// Prelude module for convenient imports.
pub mod prelude {
    pub use crate::compute::config::{
        ConfidenceInterval, Greeks, Progress, ProgressCallback, RngAlgorithm, SimulationConfig,
        SimulationResult,
    };
    pub use crate::compute::errors::{ComputeError, ComputeResult};
    pub use crate::compute::rng::{
        create_parallel_streams, generate_sequence, generate_sequence_u64, MasterRng, RngStream,
        SharedRng,
    };
    pub use crate::compute::traits::{
        ControlVariate, ImportanceSampling, PathPayoffFn, PayoffFn, QmcSequence, RandomSequence,
        SdeModel, SimulationMethod, Stratification, VarianceReduction,
    };
    pub use crate::compute::utils::{
        add_assign, approx_eq, box_muller, clamp, dot, expm1, expm1_over_x, hadamard, is_pow2,
        log1p, log_softmax, log_sum_exp, log_sum_exp_weighted, marsaglia_polar, next_pow2, norm_l1,
        norm_l2, normalize, normalize_l2, percentile, percentiles, rel_diff, safe_div, safe_ln,
        safe_sqrt, scale, softmax, validate_dimension, validate_finite, validate_non_empty,
        validate_non_negative, validate_positive, validate_probability, ziggurat_normal, KahanSum,
        OnlineMoments,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Just verify that all the main types are accessible
        let _config = SimulationConfig::new();
        let _result = SimulationResult::new(
            0.0,
            0.0,
            0.0,
            100,
            10,
            1.0,
            42,
            RngAlgorithm::Pcg64,
            false,
            0.95,
        );
        let _ci = ConfidenceInterval::new(100.0, 1.0, 10000, 0.95);
        let _greeks = Greeks::new();
        let _progress = Progress::new(0, 100, 0.0);

        let _error = ComputeError::invalid_configuration("test");
        let _result_type: ComputeResult<()> = Ok(());

        let _stream = RngStream::from_algorithm(RngAlgorithm::Pcg64, 42);
        let _shared = SharedRng::from_algorithm(RngAlgorithm::Pcg64, 42);
        let _master = MasterRng::from_algorithm(RngAlgorithm::Pcg64, 42);

        let _kahan = KahanSum::new();
        let _moments = OnlineMoments::new();
    }
}
