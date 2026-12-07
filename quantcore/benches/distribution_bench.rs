//! Distribution Benchmarks
//!
//! Benchmarks for probability distribution operations: sampling, PDF, CDF, quantile, fitting.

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
use quantcore::distributions::{
    Beta, Binomial, Distribution, Exponential, Gamma, Normal, Poisson, Uniform,
};
use quantcore::rng::{Pcg64, Rng};

const SAMPLE_SIZES: &[usize] = &[1000, 10_000, 100_000, 1_000_000];

fn bench_normal_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("normal_sampling");
    let normal = Normal::new(0.0, 1.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0; size];
                for s in &mut samples {
                    *s = normal.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_normal_pdf_cdf(c: &mut Criterion) {
    let mut group = c.benchmark_group("normal_pdf_cdf");
    let normal = Normal::new(0.0, 1.0).unwrap();
    let xs: Vec<f64> = (0..1000).map(|i| (i as f64 - 500.0) / 100.0).collect();

    group.throughput(Throughput::Elements(xs.len() as u64));
    group.bench_function("pdf", |b| {
        b.iter(|| {
            for &x in &xs {
                black_box(normal.pdf(x));
            }
        });
    });
    group.bench_function("cdf", |b| {
        b.iter(|| {
            for &x in &xs {
                black_box(normal.cdf(x));
            }
        });
    });
    group.bench_function("quantile", |b| {
        let ps: Vec<f64> = (1..1000).map(|i| i as f64 / 1000.0).collect();
        b.iter(|| {
            for &p in &ps {
                let _ = black_box(normal.quantile(p));
            }
        });
    });
    group.finish();
}

fn bench_uniform_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("uniform_sampling");
    let uniform = Uniform::new(0.0, 1.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0; size];
                for s in &mut samples {
                    *s = uniform.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_exponential_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("exponential_sampling");
    let exp = Exponential::new(1.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0; size];
                for s in &mut samples {
                    *s = exp.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_gamma_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("gamma_sampling");
    let gamma = Gamma::new(2.0, 1.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0; size];
                for s in &mut samples {
                    *s = gamma.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_beta_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("beta_sampling");
    let beta = Beta::new(2.0, 3.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0; size];
                for s in &mut samples {
                    *s = beta.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_poisson_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("poisson_sampling");
    let poisson = Poisson::new(3.0).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0f64; size];
                for s in &mut samples {
                    *s = poisson.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_binomial_sampling(c: &mut Criterion) {
    let mut group = c.benchmark_group("binomial_sampling");
    let binomial = Binomial::new(10, 0.5).unwrap();

    for size in SAMPLE_SIZES {
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("sample", size), size, |b, &size| {
            let mut rng = Pcg64::seed_from_u64(42);
            b.iter(|| {
                let mut samples = vec![0.0f64; size];
                for s in &mut samples {
                    *s = binomial.sample(&mut rng);
                }
                black_box(samples);
            });
        });
    }
    group.finish();
}

fn bench_distribution_properties(c: &mut Criterion) {
    let mut group = c.benchmark_group("distribution_properties");

    let normal = Normal::new(0.0, 1.0).unwrap();
    let uniform = Uniform::new(0.0, 1.0).unwrap();
    let exp = Exponential::new(1.0).unwrap();
    let gamma = Gamma::new(2.0, 1.0).unwrap();
    let beta = Beta::new(2.0, 3.0).unwrap();
    let poisson = Poisson::new(3.0).unwrap();
    let binomial = Binomial::new(10, 0.5).unwrap();

    group.bench_function("Normal: mean/variance", |b| {
        b.iter(|| {
            black_box(normal.mean());
            black_box(normal.variance());
        });
    });
    group.bench_function("Uniform: mean/variance", |b| {
        b.iter(|| {
            black_box(uniform.mean());
            black_box(uniform.variance());
        });
    });
    group.bench_function("Exponential: mean/variance", |b| {
        b.iter(|| {
            black_box(exp.mean());
            black_box(exp.variance());
        });
    });
    group.bench_function("Gamma: mean/variance", |b| {
        b.iter(|| {
            black_box(gamma.mean());
            black_box(gamma.variance());
        });
    });
    group.bench_function("Beta: mean/variance", |b| {
        b.iter(|| {
            black_box(beta.mean());
            black_box(beta.variance());
        });
    });
    group.bench_function("Poisson: mean/variance", |b| {
        b.iter(|| {
            black_box(poisson.mean());
            black_box(poisson.variance());
        });
    });
    group.bench_function("Binomial: mean/variance", |b| {
        b.iter(|| {
            black_box(binomial.mean());
            black_box(binomial.variance());
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_normal_sampling,
    bench_normal_pdf_cdf,
    bench_uniform_sampling,
    bench_exponential_sampling,
    bench_gamma_sampling,
    bench_beta_sampling,
    bench_poisson_sampling,
    bench_binomial_sampling,
    bench_distribution_properties
);
criterion_main!(benches);
