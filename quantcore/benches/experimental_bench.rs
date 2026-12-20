#![allow(unused_crate_dependencies)]

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use quantcore::baselines::crank_nicolson::{
    cn_american_put_sinh, cn_american_put_uniform, CnConfig,
};
use quantcore::baselines::heston_ft::{heston_full_truncation_call_mc, HestonFtParams};
use quantcore::experimental::aad_vibrato::{digital_call_aad_vibrato, VibratoParams};
use quantcore::experimental::cheb_tt_pde::{solve_cheb_tt_defect_correction_3d, ChebTtPdeConfig};
use quantcore::experimental::gem_cn::{gem_cn_american_put, GemCnConfig};
use quantcore::experimental::hbpi::{hbpi_heston_call_mc, HbpiParams};
use quantcore::experimental::msoe_mlmc::{run_msoe_mlmc, MsoeMlmcConfig};

fn bench_hbpi_vs_heston_ft(c: &mut Criterion) {
    let mut group = c.benchmark_group("hbpi_vs_heston_ft");
    for &steps in &[32usize, 128] {
        let hbpi_p = HbpiParams::with_default_gamma(100.0, 0.04, 0.5, 0.04, 1.0, 0.05, -0.7, 1.0);
        let ft_p = HestonFtParams {
            s0: 100.0,
            v0: 0.04,
            kappa: 0.5,
            theta: 0.04,
            xi: 1.0,
            rate: 0.05,
            rho: -0.7,
            maturity: 1.0,
        };
        group.bench_with_input(BenchmarkId::new("hbpi", steps), &steps, |b, &s| {
            b.iter(|| hbpi_heston_call_mc(black_box(hbpi_p), 100.0, s, 2_000, 42));
        });
        group.bench_with_input(BenchmarkId::new("heston_ft", steps), &steps, |b, &s| {
            b.iter(|| heston_full_truncation_call_mc(black_box(ft_p), 100.0, s, 2_000, 42));
        });
    }
    group.finish();
}

fn bench_gem_cn_vs_static(c: &mut Criterion) {
    let mut group = c.benchmark_group("gem_cn_vs_static");
    for &n in &[64usize, 128] {
        let base_cfg = CnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: n,
            time_steps: n,
            s_max: 400.0,
            sinh_density: 25.0,
        };
        let gem_cfg = GemCnConfig {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            space_steps: n,
            time_steps: n,
            s_max: 400.0,
            eta: 1e-4,
            smooth_passes: 2,
            relax: 0.2,
        };
        group.bench_with_input(BenchmarkId::new("uniform", n), &base_cfg, |b, cfg| {
            b.iter(|| cn_american_put_uniform(black_box(*cfg)));
        });
        group.bench_with_input(BenchmarkId::new("sinh", n), &base_cfg, |b, cfg| {
            b.iter(|| cn_american_put_sinh(black_box(*cfg)));
        });
        group.bench_with_input(BenchmarkId::new("gem_cn", n), &gem_cfg, |b, cfg| {
            b.iter(|| gem_cn_american_put(black_box(*cfg)));
        });
    }
    group.finish();
}

fn bench_experimental_systems(c: &mut Criterion) {
    let mut group = c.benchmark_group("experimental_systems");
    group.bench_function("msoe_mlmc_h0.1", |b| {
        let cfg = MsoeMlmcConfig {
            s0: 100.0,
            strike: 100.0,
            xi0: 0.04,
            hurst: 0.1,
            eta: 1.5,
            rho: -0.7,
            maturity: 0.5,
            base_steps: 8,
            refine_factor: 2,
            max_levels: 3,
            base_rank: 3,
            target_rmse: 0.1,
            seed: 42,
        };
        b.iter(|| run_msoe_mlmc(black_box(cfg), 64));
    });
    group.bench_function("cheb_tt_pde_3d_9", |b| {
        let cfg = ChebTtPdeConfig {
            nodes_per_dim: 9,
            s_max: 200.0,
            strike: 100.0,
            rate: 0.05,
            vols: [0.2, 0.25, 0.2],
            dt: 0.02,
            correction_sweeps: 4,
            damping: 0.7,
        };
        b.iter(|| solve_cheb_tt_defect_correction_3d(black_box(cfg)));
    });
    group.bench_function("aad_vibrato_digital", |b| {
        let cfg = VibratoParams {
            s0: 100.0,
            strike: 100.0,
            rate: 0.05,
            vol: 0.2,
            maturity: 1.0,
            steps: 8,
        };
        b.iter(|| digital_call_aad_vibrato(black_box(cfg), 2_000, 42));
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_hbpi_vs_heston_ft,
    bench_gem_cn_vs_static,
    bench_experimental_systems
);
criterion_main!(benches);
