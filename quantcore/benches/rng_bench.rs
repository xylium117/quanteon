//! RNG Benchmarks
//!
//! Benchmarks comparing throughput and quality of different RNG implementations.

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
use statrs as _;
use thiserror as _;

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use quantcore::rng::{ChaCha12, ChaCha8, Pcg64, Philox4x32, Rng, SplitMix64, XorShift64Star};

const SAMPLE_SIZE: usize = 1_000_000;
const SIZES: &[usize] = &[1024, 8192, 65536, 1_048_576];
const JUMP_SIZES: &[u64] = &[1000, 1_000_000, 1_000_000_000];

fn bench_next_u64(c: &mut Criterion) {
    let mut group = c.benchmark_group("next_u64");
    group.throughput(Throughput::Elements(SAMPLE_SIZE as u64));

    macro_rules! bench_rng {
        ($name:expr, $rng_type:ty) => {
            group.bench_with_input(
                BenchmarkId::new($name, SAMPLE_SIZE),
                &SAMPLE_SIZE,
                |b, _| {
                    let mut rng = <$rng_type>::seed_from_u64(42);
                    b.iter(|| {
                        for _ in 0..SAMPLE_SIZE {
                            black_box(rng.next_u64());
                        }
                    });
                },
            );
        };
    }

    bench_rng!("Pcg64", Pcg64);
    bench_rng!("XorShift64Star", XorShift64Star);
    bench_rng!("SplitMix64", SplitMix64);
    bench_rng!("ChaCha8", ChaCha8);
    bench_rng!("ChaCha12", ChaCha12);
    bench_rng!("Philox4x32", Philox4x32);

    group.finish();
}

fn bench_next_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("next_f64");
    group.throughput(Throughput::Elements(SAMPLE_SIZE as u64));

    macro_rules! bench_rng {
        ($name:expr, $rng_type:ty) => {
            group.bench_with_input(
                BenchmarkId::new($name, SAMPLE_SIZE),
                &SAMPLE_SIZE,
                |b, _| {
                    let mut rng = <$rng_type>::seed_from_u64(42);
                    b.iter(|| {
                        for _ in 0..SAMPLE_SIZE {
                            black_box(rng.next_f64());
                        }
                    });
                },
            );
        };
    }

    bench_rng!("Pcg64", Pcg64);
    bench_rng!("XorShift64Star", XorShift64Star);
    bench_rng!("SplitMix64", SplitMix64);
    bench_rng!("ChaCha8", ChaCha8);
    bench_rng!("ChaCha12", ChaCha12);
    bench_rng!("Philox4x32", Philox4x32);

    group.finish();
}

fn bench_fill_bytes(c: &mut Criterion) {
    let mut group = c.benchmark_group("fill_bytes");

    for size in SIZES {
        group.throughput(Throughput::Bytes(*size as u64));

        macro_rules! bench_rng {
            ($name:expr, $rng_type:ty) => {
                group.bench_with_input(BenchmarkId::new($name, size), size, |b, &size| {
                    let mut rng = <$rng_type>::seed_from_u64(42);
                    let mut buf = vec![0u8; size];
                    b.iter(|| {
                        rng.fill_bytes(&mut buf);
                        black_box(&buf);
                    });
                });
            };
        }

        bench_rng!("Pcg64", Pcg64);
        bench_rng!("XorShift64Star", XorShift64Star);
        bench_rng!("SplitMix64", SplitMix64);
        bench_rng!("ChaCha8", ChaCha8);
        bench_rng!("ChaCha12", ChaCha12);
        bench_rng!("Philox4x32", Philox4x32);
    }

    group.finish();
}

fn bench_jump(c: &mut Criterion) {
    let mut group = c.benchmark_group("jump");

    for jump_size in JUMP_SIZES {
        macro_rules! bench_rng {
            ($name:expr, $rng_type:ty) => {
                group.bench_with_input(
                    BenchmarkId::new($name, jump_size),
                    jump_size,
                    |b, &jump_size| {
                        let mut rng = <$rng_type>::seed_from_u64(42);
                        b.iter(|| {
                            rng.jump(jump_size);
                            black_box(&rng);
                        });
                    },
                );
            };
        }

        bench_rng!("Pcg64", Pcg64);
        bench_rng!("XorShift64Star", XorShift64Star);
        bench_rng!("SplitMix64", SplitMix64);
        bench_rng!("ChaCha8", ChaCha8);
        bench_rng!("ChaCha12", ChaCha12);
        bench_rng!("Philox4x32", Philox4x32);
    }

    group.finish();
}

fn bench_split(c: &mut Criterion) {
    let mut group = c.benchmark_group("split");

    macro_rules! bench_rng {
        ($name:expr, $rng_type:ty) => {
            group.bench_function($name, |b| {
                let mut rng = <$rng_type>::seed_from_u64(42);
                b.iter(|| {
                    let split_rng = rng.split();
                    black_box(split_rng);
                });
            });
        };
    }

    bench_rng!("Pcg64", Pcg64);
    bench_rng!("XorShift64Star", XorShift64Star);
    bench_rng!("SplitMix64", SplitMix64);
    bench_rng!("ChaCha8", ChaCha8);
    bench_rng!("ChaCha12", ChaCha12);
    bench_rng!("Philox4x32", Philox4x32);

    group.finish();
}

#[cfg(feature = "serde")]
fn bench_serialization(c: &mut Criterion) {
    let mut group = c.benchmark_group("serialization");

    macro_rules! bench_rng {
        ($name:expr, $rng_type:ty, $state_type:ty) => {
            group.bench_function($name, |b| {
                let mut rng = <$rng_type>::seed_from_u64(42);
                rng.next_u64();
                rng.next_u64();
                let state = rng.state();
                let json = serde_json::to_string(&state).unwrap();

                b.iter(|| {
                    let restored_state: $state_type = serde_json::from_str(&json).unwrap();
                    let mut rng2 = <$rng_type>::seed_from_u64(42);
                    rng2.set_state(restored_state);
                    black_box(rng2.next_u64());
                });
            });
        };
    }

    bench_rng!("Pcg64", Pcg64, quantcore::rng::Pcg64State);
    bench_rng!(
        "XorShift64Star",
        XorShift64Star,
        quantcore::rng::XorShift64StarState
    );
    bench_rng!("SplitMix64", SplitMix64, quantcore::rng::SplitMix64State);
    bench_rng!("ChaCha8", ChaCha8, quantcore::rng::ChaChaState);
    bench_rng!("ChaCha12", ChaCha12, quantcore::rng::ChaChaState);
    bench_rng!("Philox4x32", Philox4x32, quantcore::rng::Philox4x32State);

    group.finish();
}

#[cfg(not(feature = "serde"))]
fn bench_serialization(_c: &mut Criterion) {}

criterion_group!(
    benches,
    bench_next_u64,
    bench_next_f64,
    bench_fill_bytes,
    bench_jump,
    bench_split,
    bench_serialization
);
criterion_main!(benches);
