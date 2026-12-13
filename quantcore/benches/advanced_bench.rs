#![allow(unused_crate_dependencies)]

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use num_complex::Complex64;
use quantcore::advanced::{
    double_ml_ate, fno_spectral_conv_1d, notears_acyclicity, path_signature_level2,
    simulate_rough_bergomi, solve_qubo_sqa, RoughBergomiConfig,
};
use quantcore::compute::aad::black_scholes_call_aad;
use quantcore::compute::gpu::GpuExecutor;
use quantcore::compute::sde::{sample_fbm_cholesky, ExactCir, HestonModel};
use quantcore::risk::tail_risk_summary;
use quantcore::sensitivity::sobol_saltelli_indices;
use rand::rngs::StdRng;
use rand::SeedableRng;

fn bench_advanced_quantcore(c: &mut Criterion) {
    let mut group = c.benchmark_group("quantcore_advanced");

    group.bench_function("aad_black_scholes_call", |b| {
        b.iter(|| black_scholes_call_aad(black_box(100.0), 100.0, 0.05, 0.2, 1.0))
    });

    group.bench_function("sde_heston_broadie_kaya_252steps", |b| {
        let mut rng = StdRng::seed_from_u64(42);
        let model = HestonModel {
            s0: 100.0,
            rate: 0.05,
            rho: -0.7,
            cir: ExactCir {
                v0: 0.04,
                kappa: 2.0,
                theta: 0.04,
                xi: 0.3,
            },
        };
        b.iter(|| model.sample_path(1.0, 252, &mut rng))
    });

    group.bench_function("sde_fbm_cholesky_64steps", |b| {
        let mut rng = StdRng::seed_from_u64(7);
        b.iter(|| sample_fbm_cholesky(0.15, 1.0, 64, &mut rng))
    });

    group.bench_function("gpu_executor_gbm_10k_paths", |b| {
        let exec = GpuExecutor::default();
        b.iter(|| exec.run_gbm_monte_carlo(10_000, 100.0, 0.05, 0.2, 1.0, 12345))
    });

    group.bench_function("advanced_rough_bergomi_100steps_8factors", |b| {
        let mut rng = StdRng::seed_from_u64(99);
        let cfg = RoughBergomiConfig {
            s0: 100.0,
            xi0: 0.04,
            hurst: 0.1,
            eta: 1.5,
            rho: -0.7,
            num_factors: 8,
        };
        b.iter(|| simulate_rough_bergomi(cfg, 1.0, 100, &mut rng))
    });

    group.bench_function("advanced_path_signature_level2_100x4", |b| {
        let path: Vec<Vec<f64>> = (0..100)
            .map(|t| {
                let x = t as f64 * 0.01;
                vec![x, x.sin(), x.cos(), x * x]
            })
            .collect();
        b.iter(|| path_signature_level2(black_box(&path)))
    });

    group.bench_function("advanced_fno_spectral_conv_64", |b| {
        let signal: Vec<f64> = (0..64).map(|i| (i as f64 * 0.1).sin()).collect();
        let weights = vec![Complex64::new(0.8, 0.2); 16];
        b.iter(|| fno_spectral_conv_1d(black_box(&signal), black_box(&weights)))
    });

    group.bench_function("advanced_qubo_sqa_8vars", |b| {
        let mut rng = StdRng::seed_from_u64(11);
        let mut q = vec![0.0; 64];
        for i in 0..8 {
            q[i * 8 + i] = -1.5;
            if i + 1 < 8 {
                q[i * 8 + (i + 1)] = 2.0;
                q[(i + 1) * 8 + i] = 2.0;
            }
        }
        b.iter(|| solve_qubo_sqa(&q, 8, 4, 30, &mut rng))
    });

    group.bench_function("advanced_notears_acyclicity_8x8", |b| {
        let w = vec![0.1; 64];
        b.iter(|| notears_acyclicity(black_box(&w), 8))
    });

    group.bench_function("advanced_double_ml_ate_500", |b| {
        let z: Vec<f64> = (0..500).map(|i| i as f64 * 0.01).collect();
        let t: Vec<f64> = z.iter().map(|&zi| 1.5 * zi + 0.3).collect();
        let y: Vec<f64> = z
            .iter()
            .zip(t.iter())
            .map(|(&zi, &ti)| 2.0 * ti + zi)
            .collect();
        b.iter(|| double_ml_ate(&t, &y, &z))
    });

    group.bench_function("risk_tail_summary_1000", |b| {
        let returns: Vec<f64> = (-500..500).map(|i| i as f64 * 0.0002).collect();
        b.iter(|| tail_risk_summary(black_box(&returns), 0.95))
    });

    group.bench_function("sensitivity_sobol_3d_512", |b| {
        let mut rng = StdRng::seed_from_u64(5);
        let bounds = [(0.0, 1.0), (0.0, 1.0), (0.0, 1.0)];
        b.iter(|| {
            sobol_saltelli_indices(|x| 3.0 * x[0] + 2.0 * x[1] + x[2], &bounds, 512, &mut rng)
        })
    });

    group.finish();
}

criterion_group!(benches, bench_advanced_quantcore);
criterion_main!(benches);
