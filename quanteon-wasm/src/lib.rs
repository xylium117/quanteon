//! WebAssembly bindings (`wasm-bindgen`) for the Quanteon numerical engine.
//!
//! Exposes `quantcore` baselines, experimental algorithms, AAD/Vibrato Greeks,
//! rough-volatility MLMC, signature calibration, and zero-dependency portfolio
//! optimization kernels to browsers and Node.js via `@quanteon/wasm`.

pub mod portfolio;

use quantcore::baselines::crank_nicolson::{
    cn_american_put_sinh as rs_cn_sinh, cn_american_put_uniform as rs_cn_uniform, CnConfig,
};
use quantcore::baselines::heston_ft::{heston_full_truncation_call_mc, HestonFtParams};
use quantcore::compute::aad::black_scholes_call_aad as rs_bs_aad;
use quantcore::experimental::aad_vibrato::{digital_call_aad_vibrato as rs_vibrato, VibratoParams};
use quantcore::experimental::cheb_tt_pde::{
    solve_cheb_tt_defect_correction_3d as rs_cheb_tt, ChebTtPdeConfig,
};
use quantcore::experimental::gem_cn::{
    gem_cn_american_put as rs_gem_put, gem_cn_barrier_discrete_div as rs_gem_barrier, GemCnConfig,
};
use quantcore::experimental::hbpi::{hbpi_heston_call_mc as rs_hbpi, HbpiParams};
use quantcore::experimental::msoe_mlmc::{run_msoe_mlmc as rs_msoe_mlmc, MsoeMlmcConfig};
use quantcore::experimental::sig_sde::OfflineSignatureCache;
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn to_js<T: Serialize>(val: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(val).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[derive(Serialize)]
struct McSummary {
    price: f64,
    std_error: f64,
    extra: f64,
}

#[derive(Serialize)]
struct PdeSummary {
    price: f64,
    gamma: f64,
    mesh_ratio: f64,
    min_node_gap: f64,
}

#[derive(Serialize)]
struct AadSummary {
    price: f64,
    delta: f64,
    vega: f64,
    rho: f64,
    theta: f64,
}

#[derive(Serialize)]
struct VibratoSummary {
    price: f64,
    delta: f64,
    vega: f64,
    delta_std_error: f64,
}

#[derive(Serialize)]
struct ChebSummary {
    center_price: f64,
    initial_residual_linf: f64,
    final_residual_linf: f64,
}

#[derive(Serialize)]
struct MlmcSummary {
    price: f64,
    std_error: f64,
    total_work: u64,
}

/// HBPI Heston European call Monte Carlo (strictly positive variance, zero exp/log).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn hbpi_heston_call_mc(
    s0: f64,
    v0: f64,
    kappa: f64,
    theta: f64,
    xi: f64,
    rate: f64,
    rho: f64,
    maturity: f64,
    strike: f64,
    steps: usize,
    paths: usize,
    seed: u64,
) -> Result<JsValue, JsValue> {
    let p = HbpiParams::with_default_gamma(s0, v0, kappa, theta, xi, rate, rho, maturity);
    let r = rs_hbpi(p, strike, steps, paths, seed);
    to_js(&McSummary {
        price: r.price,
        std_error: r.std_error,
        extra: r.min_variance,
    })
}

/// Baseline Lord–Koekkoek–Van Dijk Full-Truncation Euler Heston call MC.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn heston_ft_call_mc(
    s0: f64,
    v0: f64,
    kappa: f64,
    theta: f64,
    xi: f64,
    rate: f64,
    rho: f64,
    maturity: f64,
    strike: f64,
    steps: usize,
    paths: usize,
    seed: u64,
) -> Result<JsValue, JsValue> {
    let p = HestonFtParams {
        s0,
        v0,
        kappa,
        theta,
        xi,
        rate,
        rho,
        maturity,
    };
    let r = heston_full_truncation_call_mc(p, strike, steps, paths, seed);
    to_js(&McSummary {
        price: r.price,
        std_error: r.std_error,
        extra: r.truncation_rate,
    })
}

/// GEM-CN moving-mesh American put solver.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn gem_cn_american_put(
    s0: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
    space_steps: usize,
    time_steps: usize,
    s_max: f64,
    eta: f64,
    smooth_passes: usize,
    relax: f64,
) -> Result<JsValue, JsValue> {
    let r = rs_gem_put(GemCnConfig {
        s0,
        strike,
        rate,
        vol,
        maturity,
        space_steps,
        time_steps,
        s_max,
        eta,
        smooth_passes,
        relax,
    });
    to_js(&PdeSummary {
        price: r.price,
        gamma: r.gamma,
        mesh_ratio: r.mesh_ratio,
        min_node_gap: r.min_node_gap,
    })
}

/// GEM-CN moving-mesh down-and-out call with discrete cash dividend.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn gem_cn_barrier_discrete_div(
    s0: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
    space_steps: usize,
    time_steps: usize,
    s_max: f64,
    eta: f64,
    barrier: f64,
    div_amount: f64,
    div_tau: f64,
) -> Result<JsValue, JsValue> {
    let r = rs_gem_barrier(
        GemCnConfig {
            s0,
            strike,
            rate,
            vol,
            maturity,
            space_steps,
            time_steps,
            s_max,
            eta,
            smooth_passes: 2,
            relax: 0.2,
        },
        barrier,
        div_amount,
        div_tau,
    );
    to_js(&PdeSummary {
        price: r.price,
        gamma: r.gamma,
        mesh_ratio: r.mesh_ratio,
        min_node_gap: r.min_node_gap,
    })
}

/// Baseline static uniform Crank-Nicolson American put.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn cn_american_put_uniform(
    s0: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
    space_steps: usize,
    time_steps: usize,
    s_max: f64,
) -> Result<JsValue, JsValue> {
    let r = rs_cn_uniform(CnConfig {
        s0,
        strike,
        rate,
        vol,
        maturity,
        space_steps,
        time_steps,
        s_max,
        sinh_density: 25.0,
    });
    to_js(&PdeSummary {
        price: r.price,
        gamma: r.gamma,
        mesh_ratio: r.mesh_ratio,
        min_node_gap: 0.0,
    })
}

/// Baseline static `sinh`-stretched Crank-Nicolson American put.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn cn_american_put_sinh(
    s0: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
    space_steps: usize,
    time_steps: usize,
    s_max: f64,
    sinh_density: f64,
) -> Result<JsValue, JsValue> {
    let r = rs_cn_sinh(CnConfig {
        s0,
        strike,
        rate,
        vol,
        maturity,
        space_steps,
        time_steps,
        s_max,
        sinh_density,
    });
    to_js(&PdeSummary {
        price: r.price,
        gamma: r.gamma,
        mesh_ratio: r.mesh_ratio,
        min_node_gap: 0.0,
    })
}

/// Dual-hierarchy adaptive mSOE-MLMC rough Bergomi European call pricer.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn run_msoe_mlmc(
    s0: f64,
    strike: f64,
    xi0: f64,
    hurst: f64,
    eta: f64,
    rho: f64,
    maturity: f64,
    base_steps: usize,
    max_levels: usize,
    base_rank: usize,
    target_rmse: f64,
    pilot_paths: usize,
    seed: u64,
) -> Result<JsValue, JsValue> {
    let r = rs_msoe_mlmc(
        MsoeMlmcConfig {
            s0,
            strike,
            xi0,
            hurst,
            eta,
            rho,
            maturity,
            base_steps,
            refine_factor: 2,
            max_levels,
            base_rank,
            target_rmse,
            seed,
        },
        pilot_paths,
    );
    to_js(&MlmcSummary {
        price: r.price,
        std_error: r.std_error,
        total_work: r.total_work,
    })
}

/// 3D Chebyshev-Lobatto predictor with implicit PDE defect correction.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn solve_cheb_tt_defect_correction_3d(
    nodes_per_dim: usize,
    s_max: f64,
    strike: f64,
    rate: f64,
    vol0: f64,
    vol1: f64,
    vol2: f64,
    dt: f64,
    correction_sweeps: usize,
    damping: f64,
) -> Result<JsValue, JsValue> {
    let r = rs_cheb_tt(ChebTtPdeConfig {
        nodes_per_dim,
        s_max,
        strike,
        rate,
        vols: [vol0, vol1, vol2],
        dt,
        correction_sweeps,
        damping,
    });
    to_js(&ChebSummary {
        center_price: r.center_price,
        initial_residual_linf: r.initial_residual_linf,
        final_residual_linf: r.final_residual_linf,
    })
}

/// Reverse-mode AAD Black-Scholes European call price and first-order Greeks.
#[wasm_bindgen]
pub fn black_scholes_call_aad(
    spot: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
) -> Result<JsValue, JsValue> {
    let g = rs_bs_aad(spot, strike, rate, vol, maturity);
    to_js(&AadSummary {
        price: g.price,
        delta: g.delta,
        vega: g.vega,
        rho: g.rho,
        theta: g.theta,
    })
}

/// Hybrid AAD–Vibrato unbiased digital call price, Delta, and Vega.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn digital_call_aad_vibrato(
    s0: f64,
    strike: f64,
    rate: f64,
    vol: f64,
    maturity: f64,
    steps: usize,
    paths: usize,
    seed: u64,
) -> Result<JsValue, JsValue> {
    let g = rs_vibrato(
        VibratoParams {
            s0,
            strike,
            rate,
            vol,
            maturity,
            steps,
        },
        paths,
        seed,
    );
    to_js(&VibratoSummary {
        price: g.price,
        delta: g.delta,
        vega: g.vega,
        delta_std_error: g.delta_std_error,
    })
}

/// Online ridge-regularized signature calibration with zero path re-simulation.
#[wasm_bindgen]
pub fn offline_sig_calibrate(
    phi_row_major: &[f64],
    n_instruments: usize,
    n_active: usize,
    targets: &[f64],
    ridge: f64,
) -> Vec<f64> {
    OfflineSignatureCache::calibrate_online(phi_row_major, n_instruments, n_active, targets, ridge)
}

/// Exact `O(n log n)` Duchi Euclidean simplex projection.
#[wasm_bindgen]
pub fn project_simplex_duchi_wasm(values: &[f64]) -> Vec<f64> {
    portfolio::project_simplex_duchi(values)
}

/// SCLHR portfolio optimizer (FISTA with adaptive restart).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn sclhr_optimize_wasm(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    mu: &[f64],
    alpha: f64,
    beta: f64,
    lambda: f64,
    max_iters: usize,
    tol: f64,
) -> Result<JsValue, JsValue> {
    let r = portfolio::sclhr_optimize(
        returns_row_major,
        t_len,
        n,
        mu,
        alpha,
        beta,
        lambda,
        max_iters,
        tol,
    );
    to_js(&r)
}

/// Certified order-1 Wasserstein DRO portfolio optimizer via PDHG.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn wasserstein_dro_solve_wasm(
    returns_row_major: &[f64],
    t_len: usize,
    n: usize,
    upper_bound: f64,
    l2_reg: f64,
    adaptive_scale: f64,
    max_iters: usize,
    gap_tol: f64,
) -> Result<JsValue, JsValue> {
    let r = portfolio::wasserstein_dro_solve(
        returns_row_major,
        t_len,
        n,
        upper_bound,
        l2_reg,
        adaptive_scale,
        max_iters,
        gap_tol,
    );
    to_js(&r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wasm_portfolio_and_pricing_kernels() {
        let proj = portfolio::project_simplex_duchi(&[0.5, -0.2, 0.9, 0.4]);
        let sum: f64 = proj.iter().sum();
        assert!((sum - 1.0).abs() < 1e-12);
        assert!(proj.iter().all(|&w| w >= 0.0));

        let hbpi_p = HbpiParams::with_default_gamma(100.0, 0.04, 2.0, 0.04, 0.3, 0.05, -0.7, 1.0);
        let r = rs_hbpi(hbpi_p, 100.0, 64, 10_000, 42);
        assert!(r.price.is_finite() && r.price > 9.5 && r.price < 11.2);
        assert!(r.min_variance > 0.0);

        let returns = vec![0.01, -0.02, 0.015, 0.005, -0.01, 0.02, 0.008, -0.005];
        let mu = vec![0.005, 0.004];
        let sclhr = portfolio::sclhr_optimize(&returns, 4, 2, &mu, 2.0, 0.5, 0.1, 200, 1e-8);
        let wsum: f64 = sclhr.weights.iter().sum();
        assert!((wsum - 1.0).abs() < 1e-9);
    }
}
