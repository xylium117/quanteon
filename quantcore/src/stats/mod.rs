//! Statistical computation module.
//!
//! This module provides descriptive statistics, hypothesis testing,
//! confidence intervals, correlation analysis, and other statistical
//! computations with a focus on numerical stability and correctness.

pub mod errors;
pub mod traits;

#[cfg(feature = "stats")]
pub mod descriptive;

#[cfg(feature = "stats")]
pub mod correlation;

#[cfg(feature = "stats")]
pub mod hypothesis;

#[cfg(feature = "stats")]
pub mod t_test;

#[cfg(feature = "stats")]
pub mod ks_test;

#[cfg(feature = "stats")]
pub mod distributions;

#[cfg(feature = "stats")]
pub use descriptive::*;

#[cfg(feature = "stats")]
pub use correlation::*;

#[cfg(feature = "stats")]
pub use hypothesis::*;

#[cfg(feature = "stats")]
pub use distributions::*;
