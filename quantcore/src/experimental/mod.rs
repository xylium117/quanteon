//! Experimental algorithms undergoing formal invariant verification and
//! head-to-head benchmarking against `crate::baselines`.
//!
//! Algorithms graduate out of `experimental/` only after passing:
//! 1. Analytical property verification
//! 2. Hostile edge-case tests
//! 3. Reproducible head-to-head benchmarks against `baselines/`

pub mod aad_vibrato;
pub mod cheb_tt_pde;
pub mod gem_cn;
pub mod hbpi;
pub mod msoe_mlmc;
pub mod sig_sde;

pub use aad_vibrato::{digital_call_aad_vibrato, VibratoGreeks, VibratoParams};
pub use cheb_tt_pde::{
    chebyshev_lobatto_nodes, solve_cheb_tt_defect_correction_3d, ChebTtPdeConfig, ChebTtPdeResult,
};
pub use gem_cn::{
    gem_cn_american_put, gem_cn_barrier_discrete_div, GemCnConfig, GemCnResult,
};
pub use hbpi::{hbpi_heston_call_mc, hbpi_variance_step, HbpiParams, HbpiResult};
pub use msoe_mlmc::{run_msoe_mlmc, MlmcLevelStat, MsoeKernel, MsoeMlmcConfig, MsoeMlmcResult};
pub use sig_sde::OfflineSignatureCache;
