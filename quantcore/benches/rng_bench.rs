//! RNG Benchmarks
//!
//! Benchmarks comparing throughput and quality of different RNG implementations.

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use quanteon_core::rng::{
    ChaCha12, ChaCha8, Pcg64, Philox4x32, Philox4x64, Rng, SplitMix64, XorShift64Star,
};

const SAMPLE_SIZE: usize = 1_000_000;

fn bench_next_u64(c: &mut Criterion) {
    let mut group = c.benchmark_group("next_u64");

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
    bench_rng!("Philox4x64", Philox4x64);

    group.finish();
}

fn bench_next_f64(c: &mut Criterion) {
    let mut group = c.benchmark_group("next_f64");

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
    bench_rng!("Philox4x64", Philox4x64);

    group.finish();
}

fn bench_fill_bytes(c: &mut Criterion) {
    let mut group = c.benchmark_group("fill_bytes");
    let sizes = [1024, 8192, 65536];

    for size in sizes {
        macro_rules! bench_rng {
            ($name:expr, $rng_type:ty) => {
                group.bench_with_input(BenchmarkId::new($name, size), &size, |b, &size| {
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
        bench_rng!("Philox4x64", Philox4x64);
    }

    group.finish();
}

fn bench_jump(c: &mut Criterion) {
    let mut group = c.benchmark_group("jump");
    let jump_sizes = [1000, 1_000_000, 1_000_000_000];

    for jump_size in jump_sizes {
        macro_rules! bench_rng {
            ($name:expr, $rng_type:ty) => {
                group.bench_with_input(
                    BenchmarkId::new($name, jump_size),
                    &jump_size,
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
        bench_rng!("Philox4x64", Philox4x64);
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
    bench_rng!("Philox4x64", Philox4x64);

    group.finish();
}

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

    bench_rng!("Pcg64", Pcg64, quanteon_core::rng::Pcg64State);
    bench_rng!(
        "XorShift64Star",
        XorShift64Star,
        quanteon_core::rng::XorShift64StarState
    );
    bench_rng!(
        "SplitMix64",
        SplitMix64,
        quanteon_core::rng::SplitMix64State
    );
    bench_rng!("ChaCha8", ChaCha8, quanteon_core::rng::ChaChaState);
    bench_rng!("ChaCha12", ChaCha12, quanteon_core::rng::ChaChaState);
    bench_rng!(
        "Philox4x32",
        Philox4x32,
        quanteon_core::rng::Philox4x32State
    );
    bench_rng!(
        "Philox4x64",
        Philox4x64,
        quanteon_core::rng::Philox4x64State
    );

    group.finish();
}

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
