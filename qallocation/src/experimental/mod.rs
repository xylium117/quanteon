//! Experimental algorithms undergoing formal invariant verification and
//! head-to-head benchmarking against `crate::baselines`.

pub mod sclhr;
pub mod wasserstein_dro;

pub use sclhr::{
    rho_sclhr, rho_sclhr_deriv, rho_sclhr_second_deriv, sclhr_curvature_bound,
    sclhr_optimize, SclhrConfig, SclhrResult,
};
pub use wasserstein_dro::{
    estimate_adaptive_delta, project_capped_simplex, wasserstein_dro_solve,
    WassersteinDroConfig, WassersteinDroResult,
};
