//! Classical reference baseline implementations for `quantcore`.
//!
//! All methods housed here are standard textbook algorithms used strictly as
//! verified reference baselines for convergence, stability, and throughput
//! comparisons against `experimental` algorithms.

pub mod crank_nicolson;
pub mod heston_ft;
pub mod thomas;

pub use crank_nicolson::{
    cn_american_put_sinh, cn_american_put_uniform, cn_barrier_discrete_div_sinh,
    cn_barrier_discrete_div_uniform, CnConfig, CnResult,
};
pub use heston_ft::{heston_full_truncation_call_mc, HestonFtParams, HestonFtResult};
pub use thomas::thomas_solve;
