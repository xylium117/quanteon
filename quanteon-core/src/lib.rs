//! Quanteon Core Engine
//!
//! Core quantitative finance engine providing probability distributions,
//! random number generation, statistical computation, and Monte Carlo simulation.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

pub mod distributions;
pub mod rng;

#[cfg(feature = "stats")]
pub mod stats;

#[cfg(test)]
mod tests {
    use crate::distributions::{Distribution, Normal, Support};
    use crate::rng::{Rng, Pcg64};

    #[test]
    fn test_normal_distribution() {
        let normal = Normal::new(0.0, 1.0).unwrap();
        assert_eq!(normal.name(), "Normal");
        assert!(matches!(normal.category(), crate::distributions::DistributionCategory::Continuous));
        assert_eq!(normal.mean(), 0.0);
        assert_eq!(normal.variance(), 1.0);

        // Test PDF at mean
        let pdf_at_mean = normal.pdf(0.0);
        assert!((pdf_at_mean - 0.39894228).abs() < 1e-6);

        // Test CDF at mean
        assert!((normal.cdf(0.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_rng_basic() {
        let mut rng = Pcg64::seed_from_u64(42);
        let _ = rng.next_u32();
        let _ = rng.next_u64();
        let _ = rng.next_f32();
        let _ = rng.next_f64();
    }

    #[test]
    fn test_distribution_sampling() {
        let normal = Normal::new(0.0, 1.0).unwrap();
        let mut rng = Pcg64::seed_from_u64(123);

        let samples: Vec<f64> = (0..100).map(|_| normal.sample(&mut rng)).collect();
        assert_eq!(samples.len(), 100);
    }
}