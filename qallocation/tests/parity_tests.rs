use nalgebra::{DMatrix, DVector};
use qallocation::deep::DeepPortfolioAllocator;
use qallocation::graph::{graph_centrality_allocation, hrp_allocation};
use qallocation::greeks::{
    aggregate_portfolio_greeks, bs_greeks, mc_lr_greeks_bs, mc_pathwise_greeks_bs, OptionParams,
    OptionPosition,
};
use qallocation::mpc::{MpcConfig, MpcSolver};
use qallocation::risk_premia::{
    FactorModelSpec, FactorTimingSignal, RiskPremiaConfig, RiskPremiaOptimizer, RiskPremiaStrategy,
};
use qallocation::robust::{solve_robust_mean_variance, AmbiguitySet};
use qallocation::solvers::SolverFactory;

// Suppress unused crate dependencies warnings (these are pulled via qallocation's dependencies)
use anyhow as _;
use arc_swap as _;
use chrono as _;
use config as _;
use figment as _;
use indexmap as _;
use metrics as _;
use metrics_exporter_prometheus as _;
use ndarray as _;
use once_cell as _;
use parking_lot as _;
use qdata as _;
use quantcore as _;
use serde as _;
use serde_json as _;
use serde_with as _;
use thiserror as _;
use tokio as _;
use tracing as _;
use tracing_subscriber as _;
use uuid as _;

#[test]
fn test_pure_rust_greeks_and_portfolio_aggregation() {
    let params = OptionParams {
        s0: 100.0,
        k: 100.0,
        r: 0.05,
        q: 0.0,
        sigma: 0.2,
        t: 1.0,
        is_call: true,
    };

    let exact = bs_greeks(&params);
    assert!(exact.price > 10.0 && exact.price < 11.0);
    assert!(exact.delta > 0.6 && exact.delta < 0.7);
    assert!(exact.gamma > 0.0);
    assert!(exact.vega > 30.0);

    let pw = mc_pathwise_greeks_bs(&params, 20_000, 42);
    assert!((pw.delta - exact.delta).abs() < 0.03);
    assert!((pw.vega - exact.vega).abs() < 3.0);

    let lr = mc_lr_greeks_bs(&params, 30_000, 7);
    assert!((lr.delta - exact.delta).abs() < 0.05);

    let agg = aggregate_portfolio_greeks(&[OptionPosition {
        symbol: "AAPL_C".to_string(),
        quantity: 10.0,
        contract_multiplier: 100.0,
        params,
    }]);
    assert!((agg.net_delta - exact.delta * 1000.0).abs() < 1e-6);
}

#[test]
fn test_robust_optimization_ambiguity_sets() {
    let mu = DVector::from_vec(vec![0.08, 0.12, 0.10]);
    let cov = DMatrix::from_row_slice(
        3,
        3,
        &[0.04, 0.01, 0.005, 0.01, 0.09, 0.01, 0.005, 0.01, 0.06],
    );

    let box_sol = solve_robust_mean_variance(
        &mu,
        &cov,
        &AmbiguitySet::Box {
            delta: vec![0.01, 0.02, 0.01],
        },
        1.0,
        0.0,
        0.7,
        120,
    );
    assert!((box_sol.weights.sum() - 1.0).abs() < 1e-6);
    assert!(box_sol.worst_case_return <= box_sol.nominal_return);

    let ellip_sol = solve_robust_mean_variance(
        &mu,
        &cov,
        &AmbiguitySet::Ellipsoidal { kappa: 0.5 },
        1.0,
        0.0,
        1.0,
        120,
    );
    assert!((ellip_sol.weights.sum() - 1.0).abs() < 1e-6);
}

#[test]
fn test_hrp_and_graph_centrality() {
    let cov = DMatrix::from_row_slice(
        3,
        3,
        &[0.04, 0.03, 0.002, 0.03, 0.05, 0.002, 0.002, 0.002, 0.03],
    );

    let w_hrp = hrp_allocation(&cov);
    assert_eq!(w_hrp.len(), 3);
    assert!((w_hrp.sum() - 1.0).abs() < 1e-6);
    assert!(w_hrp.iter().all(|&x| x >= 0.0));

    let w_cent = graph_centrality_allocation(&cov);
    assert!((w_cent.sum() - 1.0).abs() < 1e-6);
    // Asset 2 is least correlated, so should have highest centrality weight
    assert!(w_cent[2] > w_cent[0]);
}

#[test]
fn test_deep_allocator_and_mpc_and_risk_premia() {
    let returns_window = vec![
        vec![0.01, -0.005, 0.008],
        vec![0.02, 0.001, -0.002],
        vec![-0.01, 0.015, 0.004],
        vec![0.005, 0.002, 0.01],
    ];
    let deep = DeepPortfolioAllocator::new(3, 8, 42);
    let w_deep = deep.predict(&returns_window);
    assert_eq!(w_deep.len(), 3);
    assert!((w_deep.sum() - 1.0).abs() < 1e-6);
    assert!(w_deep.iter().all(|&x| x >= 0.0));

    let init = DVector::from_element(3, 1.0 / 3.0);
    let mu_path = vec![DVector::from_vec(vec![0.08, 0.10, 0.06]); 3];
    let cov = DMatrix::from_row_slice(3, 3, &[0.04, 0.01, 0.0, 0.01, 0.06, 0.01, 0.0, 0.01, 0.03]);
    let cov_path = vec![cov; 3];
    let mpc = MpcSolver::solve(&init, &mu_path, &cov_path, &MpcConfig::default());
    assert_eq!(mpc.trajectory.len(), 3);
    assert!((mpc.trajectory[0].sum() - 1.0).abs() < 1e-6);

    let factor_model = FactorModelSpec {
        factor_names: vec!["Value".to_string(), "Momentum".to_string()],
        loadings: DMatrix::from_row_slice(3, 2, &[1.1, 0.2, 0.3, 1.2, 0.7, 0.7]),
        factor_covariance: DMatrix::from_row_slice(2, 2, &[0.04, 0.005, 0.005, 0.05]),
        idiosyncratic_variance: DVector::from_vec(vec![0.01, 0.012, 0.01]),
        factor_returns: DVector::from_vec(vec![0.05, 0.06]),
    };

    let rp = RiskPremiaOptimizer::optimize(
        &factor_model,
        &RiskPremiaConfig {
            strategy: RiskPremiaStrategy::MultiFactor,
            target_exposures: vec![0.8, 0.6],
            excluded_assets: vec!["COAL".to_string()],
            ..Default::default()
        },
        None,
        &[FactorTimingSignal {
            factor: "Value".to_string(),
            expected_return: 0.03,
            signal_strength: 1.0,
            confidence: 0.9,
        }],
        Some(&["COAL".to_string(), "TECH".to_string(), "FIN".to_string()]),
    );
    assert!((rp.weights.sum() - 1.0).abs() < 1e-6);
    assert_eq!(rp.weights[0], 0.0);

    // Verify SolverFactory works without OSQP
    let admm = SolverFactory::create("admm");
    assert_eq!(admm.info().id, "admm");
}
