//! Statistics Benchmarks
//!
//! Benchmarks for descriptive statistics, correlation, hypothesis testing, and online algorithms.
//!
//! Requires the `stats` feature to be enabled.

#![cfg(feature = "stats")]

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
use quantcore::rng::{Pcg64, Rng};
use quantcore::stats::correlation::{kendall_tau, pearson, spearman};
use quantcore::stats::descriptive::{
    cv, five_number_summary, iqr, kurtosis, mad, mean, median, quantile, skewness, std,
    trimmed_mean, variance, DescriptiveConfig, QuantileMethod,
};
use quantcore::stats::hypothesis::{
    cohens_d, cohens_d_onesample, hedges_g, ks_test_1sample, ks_test_2sample, t_test_1sample,
    t_test_2sample, t_test_paired, Alternative,
};
use statrs::distribution::{ContinuousCDF, Normal};

const DATA_SIZES: &[usize] = &[100, 1_000, 10_000, 100_000, 1_000_000];

fn generate_test_data(size: usize) -> Vec<f64> {
    let mut rng = Pcg64::seed_from_u64(42);
    // Use Box-Muller transform to generate normal samples
    (0..size)
        .map(|_| {
            let u1 = rng.next_f64();
            let u2 = rng.next_f64();
            (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
        })
        .collect()
}

fn bench_descriptive_mean(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_mean");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("mean", size), &data, |b, data| {
            b.iter(|| black_box(mean(data, None).unwrap()));
        });
    }
    group.finish();
}

fn bench_descriptive_variance(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_variance");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("variance", size), &data, |b, data| {
            b.iter(|| black_box(variance(data, None).unwrap()));
        });
    }
    group.finish();
}

fn bench_descriptive_std(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_std");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));
        group.bench_with_input(BenchmarkId::new("std", size), &data, |b, data| {
            b.iter(|| black_box(std(data, None).unwrap()));
        });
    }
    group.finish();
}

fn bench_descriptive_quantiles(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_quantiles");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));

        // Median
        group.bench_with_input(BenchmarkId::new("median", size), &data, |b, data| {
            b.iter(|| black_box(median(data, None).unwrap()));
        });

        // IQR
        group.bench_with_input(BenchmarkId::new("iqr", size), &data, |b, data| {
            b.iter(|| black_box(iqr(data, None).unwrap()));
        });

        // Quantile at various probabilities
        for p in [0.25, 0.5, 0.75, 0.9, 0.95, 0.99] {
            group.bench_with_input(
                BenchmarkId::new(format!("quantile_{p}"), size),
                &data,
                |b, data| {
                    b.iter(|| black_box(quantile(data, p, None).unwrap()));
                },
            );
        }
    }
    group.finish();
}

fn bench_descriptive_robust(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_robust");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));

        // MAD
        group.bench_with_input(BenchmarkId::new("mad", size), &data, |b, data| {
            b.iter(|| black_box(mad(data, None).unwrap()));
        });

        // Trimmed mean
        group.bench_with_input(
            BenchmarkId::new("trimmed_mean_0.1", size),
            &data,
            |b, data| {
                b.iter(|| black_box(trimmed_mean(data, 0.1, None).unwrap()));
            },
        );

        // CV
        group.bench_with_input(BenchmarkId::new("cv", size), &data, |b, data| {
            b.iter(|| black_box(cv(data, None).unwrap()));
        });

        // Five number summary
        group.bench_with_input(BenchmarkId::new("five_number", size), &data, |b, data| {
            b.iter(|| black_box(five_number_summary(data, None).unwrap()));
        });
    }
    group.finish();
}

fn bench_descriptive_moments(c: &mut Criterion) {
    let mut group = c.benchmark_group("descriptive_moments");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));

        // Skewness
        group.bench_with_input(BenchmarkId::new("skewness", size), &data, |b, data| {
            b.iter(|| black_box(skewness(data, None).unwrap()));
        });

        // Kurtosis
        group.bench_with_input(BenchmarkId::new("kurtosis", size), &data, |b, data| {
            b.iter(|| black_box(kurtosis(data, None).unwrap()));
        });
    }
    group.finish();
}

fn bench_quantile_methods(c: &mut Criterion) {
    let mut group = c.benchmark_group("quantile_methods");

    let data = generate_test_data(10_000);
    let methods = [
        ("Linear", QuantileMethod::Linear),
        ("Midpoint", QuantileMethod::Midpoint),
        ("Nearest", QuantileMethod::Nearest),
        ("Lower", QuantileMethod::Lower),
        ("Higher", QuantileMethod::Higher),
    ];

    for (name, method) in methods {
        let config = DescriptiveConfig {
            quantile_method: method,
            ..Default::default()
        };
        group.bench_function(name, |b| {
            b.iter(|| black_box(quantile(&data, 0.5, Some(&config)).unwrap()));
        });
    }
    group.finish();
}

fn bench_correlation(c: &mut Criterion) {
    let mut group = c.benchmark_group("correlation");

    for size in DATA_SIZES {
        let x = generate_test_data(*size);
        let y = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));

        group.bench_with_input(BenchmarkId::new("pearson", size), &(&x, &y), |b, (x, y)| {
            b.iter(|| black_box(pearson(x, y, None).unwrap()));
        });

        group.bench_with_input(
            BenchmarkId::new("spearman", size),
            &(&x, &y),
            |b, (x, y)| {
                b.iter(|| black_box(spearman(x, y, None).unwrap()));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("kendall_tau", size),
            &(&x, &y),
            |b, (x, y)| {
                b.iter(|| black_box(kendall_tau(x, y, None).unwrap()));
            },
        );
    }
    group.finish();
}

fn bench_hypothesis_t_tests(c: &mut Criterion) {
    let mut group = c.benchmark_group("hypothesis_t_tests");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        let data2: Vec<f64> = generate_test_data(*size)
            .into_iter()
            .enumerate()
            .map(|(i, x)| x + ((i % 7) as f64 - 3.0) * 0.05)
            .collect();
        group.throughput(Throughput::Elements(*size as u64));

        // One-sample t-test
        group.bench_with_input(
            BenchmarkId::new("t_test_1sample", size),
            &data,
            |b, data| {
                b.iter(|| {
                    black_box(t_test_1sample(data, 0.0, Alternative::TwoSided, 0.95).unwrap())
                });
            },
        );

        // Two-sample t-test (pooled)
        group.bench_with_input(
            BenchmarkId::new("t_test_2sample_pooled", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| {
                    black_box(
                        t_test_2sample(data, data2, true, Alternative::TwoSided, 0.95).unwrap(),
                    )
                });
            },
        );

        // Two-sample t-test (Welch)
        group.bench_with_input(
            BenchmarkId::new("t_test_2sample_welch", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| {
                    black_box(
                        t_test_2sample(data, data2, false, Alternative::TwoSided, 0.95).unwrap(),
                    )
                });
            },
        );

        // Paired t-test
        group.bench_with_input(
            BenchmarkId::new("t_test_paired", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| {
                    black_box(t_test_paired(data, data2, Alternative::TwoSided, 0.95).unwrap())
                });
            },
        );
    }
    group.finish();
}

fn bench_hypothesis_ks_tests(c: &mut Criterion) {
    let mut group = c.benchmark_group("hypothesis_ks_tests");

    for size in [100, 1_000, 10_000, 100_000] {
        let data = generate_test_data(size);
        let data2 = generate_test_data(size);
        let normal = Normal::new(0.0, 1.0).unwrap();
        group.throughput(Throughput::Elements(size as u64));

        // One-sample KS test
        group.bench_with_input(
            BenchmarkId::new("ks_test_1sample", size),
            &data,
            |b, data| {
                b.iter(|| {
                    black_box(
                        ks_test_1sample(data, |x| normal.cdf(x), Alternative::TwoSided).unwrap(),
                    )
                });
            },
        );

        // Two-sample KS test
        group.bench_with_input(
            BenchmarkId::new("ks_test_2sample", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| black_box(ks_test_2sample(data, data2, Alternative::TwoSided).unwrap()));
            },
        );
    }
    group.finish();
}

fn bench_effect_sizes(c: &mut Criterion) {
    let mut group = c.benchmark_group("effect_sizes");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        let data2: Vec<f64> = generate_test_data(*size)
            .into_iter()
            .enumerate()
            .map(|(i, x)| x + ((i % 7) as f64 - 3.0) * 0.05)
            .collect();
        group.throughput(Throughput::Elements(*size as u64));

        group.bench_with_input(
            BenchmarkId::new("cohens_d", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| black_box(cohens_d(data, data2, true)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("hedges_g", size),
            &(&data, &data2),
            |b, (data, data2)| {
                b.iter(|| black_box(hedges_g(data, data2, true)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("cohens_d_onesample", size),
            &data,
            |b, data| {
                b.iter(|| black_box(cohens_d_onesample(data)));
            },
        );
    }
    group.finish();
}

fn bench_online_algorithms(c: &mut Criterion) {
    let mut group = c.benchmark_group("online_algorithms");

    for size in DATA_SIZES {
        let data = generate_test_data(*size);
        group.throughput(Throughput::Elements(*size as u64));

        // Welford online mean/variance
        group.bench_with_input(
            BenchmarkId::new("online_moments", size),
            &data,
            |b, data| {
                b.iter(|| {
                    use quantcore::compute::OnlineMoments;
                    let mut moments = OnlineMoments::new();
                    for &x in data {
                        moments.add(x);
                    }
                    black_box((moments.mean(), moments.variance().unwrap()));
                });
            },
        );

        // Kahan summation
        group.bench_with_input(BenchmarkId::new("kahan_sum", size), &data, |b, data| {
            b.iter(|| {
                use quantcore::compute::KahanSum;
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

criterion_group!(
    benches,
    bench_descriptive_mean,
    bench_descriptive_variance,
    bench_descriptive_std,
    bench_descriptive_quantiles,
    bench_descriptive_robust,
    bench_descriptive_moments,
    bench_quantile_methods,
    bench_correlation,
    bench_hypothesis_t_tests,
    bench_hypothesis_ks_tests,
    bench_effect_sizes,
    bench_online_algorithms
);
criterion_main!(benches);
