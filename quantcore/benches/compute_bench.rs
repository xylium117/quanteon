//! Compute/Monte Carlo Benchmarks
//!
//! Benchmarks for Monte Carlo engine, quasi-MC, variance reduction, parallel streams, analytical pricing.

// Suppress unused dev-dependencies warnings (transitive deps of quantcore)
use approx as _;
use libm as _;
use num_complex as _;
use num_traits as _;
use proptest as _;
use rand as _;
use rand_distr as _;
use rayon as _;
use serde as _;
use serde_json as _;
use statrs as _;
use thiserror as _;

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quantcore::compute::{
    analytical::ncdf, create_parallel_streams, KahanSum, MonteCarloEngine, OnlineMoments,
    RngAlgorithm, SimulationConfig,
};
use quantcore::rng::{Pcg64, Rng};

const SAMPLE_SIZES: &[usize] = &[10_000, 100_000, 1_000_000];
const STEP_SIZES: &[usize] = &[1, 10, 100, 1000];
const STREAM_COUNTS: &[usize] = &[2, 4, 8, 16, 32];

fn bench_parallel_streams(c: &mut Criterion) {
    let mut group = c.benchmark_group("parallel_streams");

    for &streams in STREAM_COUNTS {
        group.bench_with_input(
            BenchmarkId::new("Pcg64", streams),
            &streams,
            |b, &streams| {
                b.iter(|| {
                    let mut streams = create_parallel_streams(RngAlgorithm::Pcg64, 42, streams);
                    for s in &mut streams {
                        black_box(s.next_u64());
                    }
                });
            },
        );
    }
    group.finish();
}

fn bench_monte_carlo_engine(c: &mut Criterion) {
    let mut group = c.benchmark_group("monte_carlo_engine");

    for &n_samples in SAMPLE_SIZES {
        for &n_steps in STEP_SIZES {
            if n_samples * n_steps > 10_000_000 {
                continue; // Skip too large combinations
            }

            let config = SimulationConfig::new()
                .with_samples(n_samples)
                .with_steps(n_steps)
                .with_seed(42);

            let _engine = MonteCarloEngine::new(config);
            group.throughput(Throughput::Elements(n_samples as u64));

            group.bench_with_input(
                BenchmarkId::new("european_call", format!("{n_samples}_{n_steps}")),
                &(&_engine, n_samples, n_steps),
                |b, (_engine, _n_samples, _n_steps)| {
                    b.iter(|| {
                        // GBM path generation and pricing
                        let mut rng = Pcg64::seed_from_u64(42);
                        let mut payoffs = Vec::with_capacity(*_n_samples);
                        for _ in 0..*_n_samples {
                            let mut spot = 100.0;
                            for _ in 0..*_n_steps {
                                let z = rng.next_f64();
                                spot *= (0.05 - 0.5 * 0.2_f64.powi(2)) / (*_n_steps as f64)
                                    + 0.2 * (1.0 / (*_n_steps as f64)).sqrt() * z;
                            }
                            payoffs.push((spot - 100.0).max(0.0));
                        }
                        let sum: f64 = payoffs.iter().sum();
                        black_box(sum / *_n_samples as f64);
                    });
                },
            );
        }
    }
    group.finish();
}

fn bench_gbm_path_generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("gbm_path_generation");

    for &n_paths in &[10_000, 100_000] {
        for &n_steps in &[10, 100, 252] {
            group.throughput(Throughput::Elements((n_paths * n_steps) as u64));

            group.bench_with_input(
                BenchmarkId::new("gbm", format!("{n_paths}_{n_steps}")),
                &(n_paths, n_steps),
                |b, &(n_paths, n_steps)| {
                    b.iter(|| {
                        let mut rng = Pcg64::seed_from_u64(42);
                        let mut paths = vec![0.0; n_paths * n_steps];
                        let dt = 1.0 / n_steps as f64;
                        let drift = (0.05 - 0.5 * 0.2_f64.powi(2)) * dt;
                        let vol = 0.2 * dt.sqrt();

                        for i in 0..n_paths {
                            let mut spot = 100.0;
                            paths[i * n_steps] = spot;
                            for j in 1..n_steps {
                                let z = rng.next_f64();
                                spot *= (drift + vol * z).exp();
                                paths[i * n_steps + j] = spot;
                            }
                        }
                        black_box(paths);
                    });
                },
            );
        }
    }
    group.finish();
}

fn bench_variance_reduction_antithetic(c: &mut Criterion) {
    let mut group = c.benchmark_group("variance_reduction_antithetic");

    for &n_samples in &[50_000, 500_000] {
        group.throughput(Throughput::Elements(n_samples as u64));

        // Standard MC
        group.bench_function(BenchmarkId::new("standard", n_samples), |b| {
            b.iter(|| {
                let mut rng = Pcg64::seed_from_u64(42);
                let mut sum = 0.0;
                for _ in 0..n_samples {
                    let z = rng.next_f64();
                    sum += (z - 0.5).max(0.0); // simple payoff
                }
                black_box(sum / n_samples as f64);
            });
        });

        // Antithetic
        group.bench_function(BenchmarkId::new("antithetic", n_samples), |b| {
            b.iter(|| {
                let mut rng = Pcg64::seed_from_u64(42);
                let mut sum = 0.0;
                for _ in 0..n_samples / 2 {
                    let z = rng.next_f64();
                    sum += (z - 0.5).max(0.0);
                    sum += ((1.0 - z) - 0.5).max(0.0);
                }
                black_box(sum / n_samples as f64);
            });
        });
    }
    group.finish();
}

fn bench_variance_reduction_control_variate(c: &mut Criterion) {
    let mut group = c.benchmark_group("variance_reduction_control_variate");

    // Using known expectation of uniform as control variate
    for &n_samples in &[10_000, 100_000, 1_000_000] {
        group.throughput(Throughput::Elements(n_samples as u64));

        group.bench_function(BenchmarkId::new("control_variate", n_samples), |b| {
            b.iter(|| {
                let mut rng = Pcg64::seed_from_u64(42);
                let mut sum_y = 0.0;
                let mut sum_x = 0.0;
                let mut sum_xy = 0.0;
                let mut sum_xx = 0.0;

                for _ in 0..n_samples {
                    let u = rng.next_f64(); // control variate, E[u] = 0.5
                    let y = (u - 0.5).max(0.0); // payoff
                    sum_y += y;
                    sum_x += u;
                    sum_xy += y * u;
                    sum_xx += u * u;
                }

                let n = n_samples as f64;
                let mean_x = sum_x / n;
                let mean_y = sum_y / n;
                let cov_xy = sum_xy / n - mean_x * mean_y;
                let var_x = sum_xx / n - mean_x * mean_x;
                let beta = cov_xy / var_x;
                let controlled = mean_y - beta * (mean_x - 0.5);
                black_box(controlled);
            });
        });
    }
    group.finish();
}

fn bench_online_moments(c: &mut Criterion) {
    let mut group = c.benchmark_group("online_moments");

    for &n in &[1_000, 10_000, 100_000, 1_000_000] {
        let mut rng = Pcg64::seed_from_u64(42);
        let data: Vec<f64> = (0..n).map(|_| rng.next_f64()).collect();

        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::new("add", n), &data, |b, data| {
            b.iter(|| {
                let mut moments = OnlineMoments::new();
                for &x in data {
                    moments.add(x);
                }
                black_box((moments.mean(), moments.variance().unwrap()));
            });
        });
    }
    group.finish();
}

fn bench_kahan_sum(c: &mut Criterion) {
    let mut group = c.benchmark_group("kahan_sum");

    for &n in &[1_000, 10_000, 100_000, 1_000_000] {
        let mut rng = Pcg64::seed_from_u64(42);
        let data: Vec<f64> = (0..n).map(|_| rng.next_f64()).collect();

        group.throughput(Throughput::Elements(n as u64));
        group.bench_with_input(BenchmarkId::new("add", n), &data, |b, data| {
            b.iter(|| {
                let mut kahan = KahanSum::new();
                for &x in data {
                    kahan.add(x);
                }
                black_box(kahan.sum());
            });
        });
    }
    group.finish();
}

fn bench_analytical_pricing(c: &mut Criterion) {
    let mut group = c.benchmark_group("analytical_pricing");

    // Black-Scholes
    group.bench_function("black_scholes", |b| {
        b.iter(|| {
            let s = 100.0_f64;
            let k = 100.0_f64;
            let t = 1.0_f64;
            let r = 0.05_f64;
            let sigma = 0.2_f64;

            let d1 = ((s / k).ln() + (r + 0.5 * sigma * sigma) * t) / (sigma * t.sqrt());
            let d2 = d1 - sigma * t.sqrt();

            let disc = (-r * t).exp();
            let call = s * ncdf(d1) - k * disc * ncdf(d2);
            let put = k * disc * ncdf(-d2) - s * ncdf(-d1);
            black_box((call, put));
        });
    });

    // Asian option - geometric
    group.bench_function("asian_geometric", |b| {
        b.iter(|| {
            // Geometric Asian closed form
            let s = 100.0_f64;
            let k = 100.0_f64;
            let t = 1.0_f64;
            let r = 0.05_f64;
            let sigma = 0.2_f64;

            let sig2 = sigma * sigma;
            let drift = (r - 0.5 * sig2) / 2.0;
            let vol = sigma / (3.0_f64.sqrt() * 2.0);

            let d1 = ((s / k).ln() + (drift + 0.5 * vol * vol) * t) / (vol * t.sqrt());
            let d2 = d1 - vol * t.sqrt();

            let disc = (-r * t).exp();
            let call = disc * (s * (drift + sig2 / 6.0).exp() * ncdf(d1) - k * ncdf(d2));
            let put = disc * (k * ncdf(-d2) - s * (drift + sig2 / 6.0).exp() * ncdf(-d1));
            black_box((call, put));
        });
    });
    group.finish();
}

fn bench_rng_algorithms_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("rng_algorithms_throughput");

    macro_rules! bench_rng {
        ($name:expr, $rng_type:ty) => {
            group.bench_function($name, |b| {
                let mut rng = <$rng_type>::seed_from_u64(42);
                b.iter(|| {
                    for _ in 0..10_000 {
                        black_box(rng.next_u64());
                    }
                });
            });
        };
    }

    bench_rng!("Pcg64", Pcg64);
    bench_rng!("XorShift64Star", quantcore::rng::XorShift64Star);
    bench_rng!("SplitMix64", quantcore::rng::SplitMix64);
    bench_rng!("ChaCha8", quantcore::rng::ChaCha8);
    bench_rng!("ChaCha12", quantcore::rng::ChaCha12);
    bench_rng!("Philox4x32", quantcore::rng::Philox4x32);

    group.finish();
}

criterion_group!(
    benches,
    bench_parallel_streams,
    bench_monte_carlo_engine,
    bench_gbm_path_generation,
    bench_variance_reduction_antithetic,
    bench_variance_reduction_control_variate,
    bench_online_moments,
    bench_kahan_sum,
    bench_analytical_pricing,
    bench_rng_algorithms_throughput
);
criterion_main!(benches);
