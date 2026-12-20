#![allow(unused_crate_dependencies)]

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use qallocation::experimental::sclhr::{sclhr_optimize, SclhrConfig};
use qallocation::experimental::wasserstein_dro::{wasserstein_dro_solve, WassersteinDroConfig};

fn make_returns(t_len: usize, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut ret = vec![0.0_f64; t_len * n];
    let mut s: u32 = 12345;
    for v in &mut ret {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        *v = (s as f64 / u32::MAX as f64 - 0.5) * 0.06;
    }
    let mu: Vec<f64> = (0..n).map(|i| 0.0005 * ((i % 7) as f64 - 3.0)).collect();
    (ret, mu)
}

fn bench_qallocation_experimental(c: &mut Criterion) {
    let mut group = c.benchmark_group("qallocation_experimental");
    for &n in &[50usize, 200] {
        let t_len = 60usize;
        let (ret, mu) = make_returns(t_len, n);
        let sclhr_cfg = SclhrConfig {
            alpha: 4.0,
            beta: 1.0,
            lambda: 0.1,
            max_iters: 400,
            tol: 1e-7,
        };
        group.bench_with_input(
            BenchmarkId::new("sclhr_optimize", format!("n{n}")),
            &n,
            |b, &n| {
                b.iter(|| {
                    sclhr_optimize(black_box(&ret), t_len, n, black_box(&mu), sclhr_cfg, None)
                });
            },
        );

        let wdro_cfg = WassersteinDroConfig {
            upper_bound: (2.0 / n as f64).max(0.05),
            l2_reg: 0.5,
            fixed_delta: None,
            adaptive_scale: 1.0,
            max_iters: 400,
            gap_tol: 1e-5,
        };
        group.bench_with_input(
            BenchmarkId::new("wasserstein_dro_solve", format!("n{n}")),
            &n,
            |b, &n| {
                b.iter(|| wasserstein_dro_solve(black_box(&ret), t_len, n, wdro_cfg, None));
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_qallocation_experimental);
criterion_main!(benches);
