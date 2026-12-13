//! Probability distributions module.
//!
//! This module provides a comprehensive framework for probability distributions
//! including:
//! - Core traits for distribution behavior (`traits`)
//! - Error types (`errors`)
//! - Parameter validation utilities (`params`)
//! - Continuous distributions (`continuous`)
//! - Discrete distributions (`discrete`)
//!
//! # Features
//!
//! * **serde**: Enable serialization/deserialization support for distributions
//! * **rayon**: Enable parallel computation support
//!
//! # Example
//!
//! ```rust
//! use quantcore::distributions::{Normal, Distribution, Support};
//!
//! let normal = Normal::new(0.0, 1.0).unwrap();
//! assert_eq!(normal.name(), "Normal");
//! assert_eq!(normal.mean(), 0.0);
//! assert_eq!(normal.variance(), 1.0);
//!
//! // Sample from the distribution
//! use quantcore::rng::{Rng, Pcg64};
//! let mut rng = Pcg64::seed_from_u64(42);
//! let sample = normal.sample(&mut rng);
//! ```
//!
//! # Distribution Categories
//!
//! - **Continuous**: Normal, Uniform, Exponential, LogNormal, Gamma, Beta, Weibull, Pareto, StudentT, ChiSquared, F
//! - **Discrete**: Binomial, Poisson, Geometric, NegativeBinomial, Hypergeometric, Categorical
//! - **Composite**: Mixture, Shifted, Scaled, Truncated

pub mod continuous;
pub mod discrete;
pub mod errors;
pub mod params;
pub mod traits;

// Re-export core types
pub use errors::{DistributionError, DistributionResult, FitError, ParameterError};
pub use params::{
    validate_all, validate_finite, validate_fit_data, validate_ordered, validate_ordered_inclusive,
    Integer, NonNegative, Positive, PositiveInteger, UnitInterval, UnitIntervalClosed,
    ValidateParameter,
};
pub use traits::{
    Distribution, DistributionCategory, FitOptions, FitResult, LocationScale, MethodOfMoments,
    Support, Transform,
};

// Re-export continuous distributions
pub use continuous::{
    Beta, Cauchy, Exponential, Gamma, Laplace, LogNormal, Normal, Pareto, Uniform,
};

// Re-export discrete distributions
pub use discrete::{Binomial, Geometric, Hypergeometric, NegativeBinomial, Poisson};

// Re-export transform types
pub use traits::{Empirical, Mixture, Scaled, Shifted, ShiftedScaled, Truncated};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Pcg64, Rng};

    #[test]
    fn test_module_exports() {
        // Test that all expected types are accessible
        let _normal = Normal::new(0.0, 1.0).unwrap();
        let _uniform = Uniform::new(0.0, 1.0).unwrap();
        let _exponential = Exponential::new(1.0).unwrap();
        let _lognormal = LogNormal::new(0.0, 1.0).unwrap();
        let _gamma = Gamma::new(1.0, 1.0).unwrap();
        let _beta = Beta::new(1.0, 1.0).unwrap();

        // Test errors
        let _err: DistributionError = DistributionError::InvalidInput {
            message: "test".to_string(),
        };
        let _err: ParameterError = ParameterError::OutOfBounds {
            name: "test",
            constraint: "> 0",
            value: -1.0,
        };
        let _err: FitError = FitError::NotSupported;

        // Test params validators
        let _validator = Positive;
        let _validator = NonNegative;
        let _validator = UnitInterval;
        let _validator = Integer;

        // Test validation functions
        let _ = validate_ordered("a", 0.0, "b", 1.0);
        let _ = validate_fit_data(&[1.0, 2.0], 2, None);
        let _ = validate_finite(&[1.0, 2.0], "test");

        // Test traits
        let _category = DistributionCategory::Continuous;
        let _support = Support::Real;
        let _options = FitOptions::default();
    }

    #[test]
    fn test_basic_distribution_usage() {
        let normal = Normal::new(5.0, 2.0).unwrap();
        assert_eq!(normal.name(), "Normal");
        assert_eq!(normal.category(), DistributionCategory::Continuous);
        assert_eq!(normal.mean(), 5.0);
        assert_eq!(normal.variance(), 4.0);
        assert_eq!(normal.support(), Support::Real);

        let mut rng = Pcg64::seed_from_u64(42);
        let sample = normal.sample(&mut rng);
        assert!(sample.is_finite());
    }

    #[test]
    fn test_serialization() {
        #[cfg(feature = "serde")]
        {
            let normal = Normal::new(1.5, 2.5).unwrap();
            let json = serde_json::to_string(&normal).unwrap();
            let deserialized: Normal = serde_json::from_str(&json).unwrap();
            assert_eq!(deserialized.mean(), 1.5);
            assert_eq!(deserialized.std_dev(), 2.5);
        }
    }
}
