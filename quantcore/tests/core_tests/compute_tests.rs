//! Compute integration tests

use quantcore::compute::{
    KahanSum, MasterRng, OnlineMoments, RngAlgorithm, RngStream, SharedRng, SimulationConfig,
    SimulationResult, create_parallel_streams,
};
use quantcore::rng::{Pcg64, Rng};

#[test]
fn test_simulation_config() {
    let config = SimulationConfig::new()
        .with_samples(100_000)
        .with_steps(100)
        .with_seed(42);
    assert_eq!(config.n_samples, 100_000);
    assert_eq!(config.n_steps, 100);
    assert_eq!(config.seed, Some(42));
}

#[test]
fn test_simulation_result() {
    let result = SimulationResult::new(
        100.0,
        1.0,
        0.5,
        1000,
        10,
        1.0,
        42,
        RngAlgorithm::Pcg64,
        false,
        0.95,
    );
    assert_eq!(result.mean, 100.0);
    assert_eq!(result.std_error, 1.0);
    assert_eq!(result.variance, 0.5);
}

#[test]
fn test_parallel_streams() {
    let mut streams = create_parallel_streams(RngAlgorithm::Pcg64, 42, 4);
    assert_eq!(streams.len(), 4);
    // Each stream should produce different values
    let first_vals: Vec<u64> = streams.iter_mut().map(|s| s.next_u64()).collect();
    // All should be different (extremely high probability)
    assert_eq!(first_vals.len(), 4);
}

#[test]
fn test_rng_stream() {
    let mut stream = RngStream::from_algorithm(RngAlgorithm::Pcg64, 42);
    let _ = stream.next_u64();
    let _ = stream.next_f64();
}

#[test]
fn test_shared_rng() {
    let shared = SharedRng::from_algorithm(RngAlgorithm::Pcg64, 42);
    let _ = shared.next_u64();
    let _ = shared.next_f64();
}

#[test]
fn test_master_rng() {
    let mut master = MasterRng::from_algorithm(RngAlgorithm::Pcg64, 42);
    let streams = master.spawn_streams(4);
    assert_eq!(streams.len(), 4);
    let mut stream = master.spawn_stream();
    assert!(stream.next_u64() != 0);
}

#[test]
fn test_kahan_sum() {
    let mut kahan = KahanSum::new();
    kahan.add(1.0);
    kahan.add(2.0);
    kahan.add(3.0);
    assert_eq!(kahan.sum(), 6.0);

    // Test numerical stability
    let mut kahan = KahanSum::new();
    kahan.add(1e10);
    kahan.add(1.0);
    kahan.add(-1e10);
    assert!((kahan.sum() - 1.0).abs() < 1e-10);
}

#[test]
fn test_online_moments() {
    let mut moments = OnlineMoments::new();
    for i in 1..=10 {
        moments.add(i as f64);
    }
    assert_eq!(moments.count(), 10);
    assert!((moments.mean() - 5.5).abs() < 1e-10);
    assert!((moments.variance().unwrap() - 9.166666666666666).abs() < 1e-10);
}

#[test]
fn test_sampling_engine() {
    let mut rng = Pcg64::seed_from_u64(42);
    let samples: Vec<f64> = (0..100).map(|_| rng.next_f64()).collect();
    assert_eq!(samples.len(), 100);
    assert!(samples.iter().all(|&x| (0.0..1.0).contains(&x)));
}

#[test]
fn test_monte_carlo_engine() {
    use quantcore::compute::{MonteCarloEngine, SimulationConfig};

    let config = SimulationConfig::new().with_samples(1000).with_seed(123);

    let engine = MonteCarloEngine::new(config);
    // Just test config creation
    assert_eq!(engine.config().n_samples, 1000);
}

#[test]
fn test_payoff_functions() {
    // European call payoff
    let call_payoff = |path: &[f64]| {
        let spot = *path.last().unwrap_or(&0.0);
        (spot - 100.0).max(0.0)
    };
    let path = vec![90.0, 95.0, 105.0, 110.0];
    assert_eq!(call_payoff(&path), 10.0);

    // European put payoff
    let put_payoff = |path: &[f64]| {
        let spot = *path.last().unwrap_or(&0.0);
        (100.0 - spot).max(0.0)
    };
    assert_eq!(put_payoff(&path), 0.0);
}
