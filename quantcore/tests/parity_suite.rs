#![allow(unused_crate_dependencies)]

use num_complex::Complex64;
use quantcore::advanced::{
    double_ml_ate, fno_spectral_conv_1d, martingale_neural_sde_path, mps_contract_amplitude,
    notears_acyclicity, path_signature_level2, pearl_do_intervention, signature_mmd_squared,
    simulate_rough_bergomi, solve_qubo_sqa, RoughBergomiConfig,
};
use quantcore::compute::aad::black_scholes_call_aad;
use quantcore::compute::cluster::{
    ClusterCoordinator, ClusterShard, InMemoryTransport, NodeStatus,
};
use quantcore::compute::gpu::{
    compute_dispatch_count, GpuExecutor, PATHGEN_SHADER_WGSL, REDUCE_SHADER_WGSL, RNG_SHADER_WGSL,
};
use quantcore::compute::sde::{sample_fbm_cholesky, ExactCir, ExactGbm, HestonModel};
use quantcore::distributions::{Cauchy, Distribution, Hypergeometric, Laplace, Pareto};
use quantcore::risk::{
    cvar_historical, fit_gpd_pot, hill_tail_index, tail_risk_summary, var_bootstrap,
    var_cornish_fisher, var_historical, var_parametric,
};
use quantcore::rng::{Pcg64, Rng as QuantRng};
use quantcore::sensitivity::{oat_tornado, sobol_saltelli_indices};
use rand::rngs::StdRng;
use rand::SeedableRng;

#[test]
fn integration_aad_and_exact_sdes() {
    let g = black_scholes_call_aad(100.0, 100.0, 0.05, 0.2, 1.0);
    assert!((g.price - 10.45058).abs() < 1e-4);
    assert!(g.delta > 0.6 && g.delta < 0.65);
    assert!(g.vega > 35.0 && g.vega < 40.0);

    let mut rng = StdRng::seed_from_u64(101);
    let gbm = ExactGbm {
        s0: 100.0,
        drift: 0.05,
        vol: 0.2,
    };
    let path = gbm.sample_path(1.0, 252, &mut rng);
    assert_eq!(path.len(), 253);

    let heston = HestonModel {
        s0: 100.0,
        rate: 0.05,
        rho: -0.65,
        cir: ExactCir {
            v0: 0.04,
            kappa: 2.0,
            theta: 0.04,
            xi: 0.3,
        },
    };
    let (sp, vp) = heston.sample_path(1.0, 100, &mut rng);
    assert!(sp.iter().all(|&x| x > 0.0));
    assert!(vp.iter().all(|&v| v >= 0.0));

    let fbm = sample_fbm_cholesky(0.12, 1.0, 32, &mut rng);
    assert_eq!(fbm.len(), 33);
}

#[test]
fn integration_gpu_executor_and_wgsl_shaders() {
    assert!(RNG_SHADER_WGSL.contains("@compute"));
    assert!(PATHGEN_SHADER_WGSL.contains("@compute"));
    assert!(REDUCE_SHADER_WGSL.contains("@compute"));
    assert_eq!(compute_dispatch_count(1025, 256), 5);

    let exec = GpuExecutor::default();
    let normals = exec.generate_normals(2048, 42);
    assert_eq!(normals.len(), 2048);

    let res = exec.run_gbm_monte_carlo(25_000, 100.0, 0.05, 0.2, 1.0, 42);
    assert_eq!(res.count, 25_000);
    assert!((res.mean - 105.127).abs() < 1.5);
}

#[test]
fn integration_tail_risk_and_sensitivity() {
    let mut rng = StdRng::seed_from_u64(42);
    let returns: Vec<f64> = (-200..=200).map(|i| i as f64 * 0.0005).collect();
    let summary = tail_risk_summary(&returns, 0.95);
    assert!(summary.cvar_historical >= summary.var_historical);
    assert!(var_historical(&returns, 0.99) >= var_historical(&returns, 0.95));
    assert!(cvar_historical(&returns, 0.95) > 0.0);
    assert!(var_parametric(&returns, 0.95) > 0.0);
    assert!(var_cornish_fisher(&returns, 0.95) > 0.0);
    assert!(var_bootstrap(&returns, 0.95, 50, &mut rng) > 0.0);
    assert!(hill_tail_index(&returns, 20) > 0.0);
    assert!(fit_gpd_pot(&returns, 0.05).exceedances > 0);

    let bounds = [(0.0, 1.0), (0.0, 1.0)];
    let idx = sobol_saltelli_indices(|x| 4.0 * x[0] + x[1], &bounds, 1000, &mut rng);
    assert!(idx.first_order[0] > idx.first_order[1]);

    let bars = oat_tornado(|x| 4.0 * x[0] + x[1], &[0.5, 0.5], &bounds);
    assert_eq!(bars[0].index, 0);
}

#[test]
fn integration_advanced_frontier_algorithms() {
    let mut rng = StdRng::seed_from_u64(77);
    let (sp, vp) = simulate_rough_bergomi(
        RoughBergomiConfig {
            s0: 100.0,
            xi0: 0.04,
            hurst: 0.1,
            eta: 1.5,
            rho: -0.7,
            num_factors: 6,
        },
        1.0,
        50,
        &mut rng,
    );
    assert_eq!(sp.len(), 51);
    assert!(vp.iter().all(|&v| v > 0.0));

    let p = vec![vec![0.0, 0.0], vec![1.0, 1.0], vec![2.0, 3.0]];
    assert_eq!(path_signature_level2(&p).len(), 6);
    assert!(signature_mmd_squared(std::slice::from_ref(&p), std::slice::from_ref(&p)) < 1e-12);

    let out = fno_spectral_conv_1d(&[1.0, 0.0, -1.0, 0.0], &[Complex64::new(1.0, 0.0); 2]);
    assert_eq!(out.len(), 4);

    let sol = solve_qubo_sqa(&[-2.0, 5.0, 5.0, -3.0], 2, 6, 80, &mut rng);
    assert_eq!(sol.bits, vec![0, 1]);

    assert!(notears_acyclicity(&[0.0, 1.0, 0.0, 0.0], 2) < 1e-12);
    assert!(notears_acyclicity(&[0.0, 1.0, 1.0, 0.0], 2) > 0.5);

    let z: Vec<f64> = (0..40).map(|i| i as f64 * 0.1).collect();
    let t: Vec<f64> = z
        .iter()
        .enumerate()
        .map(|(i, &zi)| zi + (i % 4) as f64)
        .collect();
    let y: Vec<f64> = z
        .iter()
        .zip(t.iter())
        .map(|(&zi, &ti)| 2.5 * ti - 0.8 * zi)
        .collect();
    assert!((double_ml_ate(&t, &y, &z) - 2.5).abs() < 1e-10);

    // Pearl do-calculus: 0 -> 1 with weight 2.0, do(X0 = 3.0) => X1 = 6.0
    let sem_w = [0.0, 2.0, 0.0, 0.0];
    let x_do = pearl_do_intervention(&sem_w, 2, &[0.0, 0.0], 0, 3.0);
    assert!((x_do[0] - 3.0).abs() < 1e-12);
    assert!((x_do[1] - 6.0).abs() < 1e-12);

    // MPS Tensor-Train contraction (identity cores of bond=2 => trace = 2.0)
    let id2 = vec![1.0, 0.0, 0.0, 1.0];
    let cores = vec![([id2.clone(), id2.clone()], 2), ([id2.clone(), id2], 2)];
    assert!((mps_contract_amplitude(&cores, &[0, 1]) - 2.0).abs() < 1e-12);

    // Martingale Neural SDE path positivity
    let nsde = martingale_neural_sde_path(100.0, 0.05, &[-1.2, 0.1, 0.05], 1.0, 50, &mut rng);
    assert_eq!(nsde.len(), 51);
    assert!(nsde.iter().all(|&s| s > 0.0 && s.is_finite()));
}

#[test]
fn integration_additional_distributions_and_cluster_coordination() {
    let mut rng = Pcg64::seed_from_u64(42);

    // Cauchy
    let cauchy = Cauchy::new(0.0, 1.0).unwrap();
    assert!((cauchy.pdf(0.0) - std::f64::consts::FRAC_1_PI).abs() < 1e-12);
    assert!((cauchy.cdf(0.0) - 0.5).abs() < 1e-12);
    assert!(cauchy.mean().is_nan());
    assert!((cauchy.quantile(0.75).unwrap() - 1.0).abs() < 1e-12);
    assert!(cauchy.sample(&mut rng).is_finite());

    // Laplace
    let laplace = Laplace::new(1.0, 2.0).unwrap();
    assert!((laplace.pdf(1.0) - 0.25).abs() < 1e-12);
    assert!((laplace.cdf(1.0) - 0.5).abs() < 1e-12);
    assert!((laplace.mean() - 1.0).abs() < 1e-12);
    assert!((laplace.variance() - 8.0).abs() < 1e-12);
    assert!((laplace.quantile(0.5).unwrap() - 1.0).abs() < 1e-12);

    // Pareto
    let pareto = Pareto::new(1.0, 3.0).unwrap();
    assert!((pareto.pdf(1.0) - 3.0).abs() < 1e-12);
    assert!((pareto.cdf(2.0) - 0.875).abs() < 1e-12);
    assert!((pareto.mean() - 1.5).abs() < 1e-12);
    assert!((pareto.variance() - 0.75).abs() < 1e-12);
    assert!((pareto.quantile(0.875).unwrap() - 2.0).abs() < 1e-12);

    // Hypergeometric
    let hyp = Hypergeometric::new(50, 20, 10).unwrap();
    assert!((hyp.mean() - 4.0).abs() < 1e-12);
    assert!((hyp.cdf(10.0) - 1.0).abs() < 1e-12);
    let draw = hyp.sample(&mut rng);
    assert!((0.0..=10.0).contains(&draw));

    // Multi-Node ClusterCoordinator with failover + stale eviction
    let transport = InMemoryTransport::new();
    transport.register_handler("node-a", |s| (s.iterations as f64) * 2.0);
    transport.register_handler("node-b", |s| (s.iterations as f64) * 2.0);
    transport.set_offline("node-a", true);

    let mut cluster = ClusterCoordinator::new(transport, 5_000, 2);
    cluster.register_node("node-a", "http://node-a:8080", 8, true, 1_000);
    cluster.register_node("node-b", "http://node-b:8080", 4, false, 1_000);

    let shards = vec![
        ClusterShard {
            shard_id: "s1".into(),
            job_id: "j1".into(),
            seed: 1,
            iterations: 100,
        },
        ClusterShard {
            shard_id: "s2".into(),
            job_id: "j1".into(),
            seed: 2,
            iterations: 200,
        },
    ];
    let results = cluster.execute_shards(&shards, 1_500).unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| r.node_id == "node-b"));

    let evicted = cluster.evict_stale_nodes(20_000);
    assert_eq!(evicted.len(), 2);
    assert!(cluster
        .nodes()
        .iter()
        .all(|n| n.status == NodeStatus::Offline));
}
