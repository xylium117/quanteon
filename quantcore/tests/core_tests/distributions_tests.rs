//! Distribution integration tests

use quantcore::distributions::{
    continuous, discrete, Beta, Binomial, Distribution, DistributionCategory, Exponential, Gamma,
    Normal, Poisson, Uniform,
};
use quantcore::rng::{Pcg64, Rng};

#[test]
fn test_normal_distribution_properties() {
    let normal = Normal::new(0.0, 1.0).unwrap();
    assert_eq!(normal.name(), "Normal");
    assert!(matches!(
        normal.category(),
        DistributionCategory::Continuous
    ));
    assert_eq!(normal.mean(), 0.0);
    assert_eq!(normal.variance(), 1.0);
    assert!((normal.pdf(0.0) - 0.39894228).abs() < 1e-6);
    assert!((normal.cdf(0.0) - 0.5).abs() < 1e-6);
}

#[test]
fn test_normal_distribution_sampling() {
    let normal = Normal::new(0.0, 1.0).unwrap();
    let mut rng = Pcg64::seed_from_u64(123);
    let samples: Vec<f64> = (0..1000).map(|_| normal.sample(&mut rng)).collect();
    assert_eq!(samples.len(), 1000);
    // Sample mean should be close to 0
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    assert!(mean.abs() < 0.1);
    // Sample variance should be close to 1
    let var = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (samples.len() - 1) as f64;
    assert!((var - 1.0).abs() < 0.1);
}

#[test]
fn test_exponential_distribution() {
    let exp = Exponential::new(1.0).unwrap();
    assert_eq!(exp.name(), "Exponential");
    assert!(matches!(exp.category(), DistributionCategory::Continuous));
    assert_eq!(exp.mean(), 1.0);
    assert_eq!(exp.variance(), 1.0);
    assert!((exp.pdf(0.0) - 1.0).abs() < 1e-6);
    assert!((exp.cdf(1.0) - (1.0 - (-1.0_f64).exp())).abs() < 1e-6);
}

#[test]
fn test_uniform_distribution() {
    let uniform = Uniform::new(0.0, 1.0).unwrap();
    assert_eq!(uniform.name(), "Uniform");
    assert!(matches!(
        uniform.category(),
        DistributionCategory::Continuous
    ));
    assert_eq!(uniform.mean(), 0.5);
    assert!((uniform.variance() - 1.0 / 12.0).abs() < 1e-10);
    assert!((uniform.pdf(0.5) - 1.0).abs() < 1e-6);
    assert!((uniform.cdf(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn test_gamma_distribution() {
    let gamma = Gamma::new(2.0, 1.0).unwrap();
    assert_eq!(gamma.name(), "Gamma");
    assert!(matches!(gamma.category(), DistributionCategory::Continuous));
    assert_eq!(gamma.mean(), 2.0);
    assert_eq!(gamma.variance(), 2.0);
}

#[test]
fn test_beta_distribution() {
    let beta = Beta::new(2.0, 3.0).unwrap();
    assert_eq!(beta.name(), "Beta");
    assert!(matches!(beta.category(), DistributionCategory::Continuous));
    assert!((beta.mean() - 0.4).abs() < 1e-10);
    assert!((beta.variance() - 0.04).abs() < 1e-10);
}

#[test]
fn test_poisson_distribution() {
    let poisson = Poisson::new(3.0).unwrap();
    assert_eq!(poisson.name(), "Poisson");
    assert!(matches!(poisson.category(), DistributionCategory::Discrete));
    assert_eq!(poisson.mean(), 3.0);
    assert_eq!(poisson.variance(), 3.0);
    // P(X=0) = e^-3
    assert!((poisson.pdf(0.0) - (-3.0_f64).exp()).abs() < 1e-6);
}

#[test]
fn test_binomial_distribution() {
    let binomial = Binomial::new(10, 0.5).unwrap();
    assert_eq!(binomial.name(), "Binomial");
    assert!(matches!(
        binomial.category(),
        DistributionCategory::Discrete
    ));
    assert_eq!(binomial.mean(), 5.0);
    assert_eq!(binomial.variance(), 2.5);
    // P(X=5) = C(10,5) * 0.5^10
    let expected = 252.0 * 0.5_f64.powi(10);
    assert!((binomial.pdf(5.0) - expected).abs() < 1e-6);
}

#[test]
fn test_distribution_edge_cases() {
    // Normal with different parameters
    let normal = Normal::new(5.0, 2.0).unwrap();
    assert_eq!(normal.mean(), 5.0);
    assert_eq!(normal.variance(), 4.0);

    // Exponential with different rate
    let exp = Exponential::new(2.0).unwrap();
    assert_eq!(exp.mean(), 0.5);
    assert_eq!(exp.variance(), 0.25);
}

#[test]
fn test_distribution_error_conditions() {
    // Normal with invalid sigma
    assert!(Normal::new(0.0, -1.0).is_err());
    assert!(Normal::new(0.0, 0.0).is_err());

    // Exponential with invalid rate
    assert!(Exponential::new(-1.0).is_err());
    assert!(Exponential::new(0.0).is_err());

    // Uniform with invalid bounds
    assert!(Uniform::new(1.0, 0.0).is_err());

    // Gamma with invalid params
    assert!(Gamma::new(-1.0, 1.0).is_err());
    assert!(Gamma::new(1.0, -1.0).is_err());

    // Beta with invalid params
    assert!(Beta::new(-1.0, 1.0).is_err());
    assert!(Beta::new(1.0, -1.0).is_err());

    // Poisson with invalid lambda
    assert!(Poisson::new(-1.0).is_err());

    // Binomial with invalid params
    assert!(Binomial::new(10, -0.5).is_err());
    assert!(Binomial::new(10, 1.5).is_err());
}
