//! Quanteon Core Engine
//!
//! Core quantitative finance engine providing probability distributions,
//! random number generation, statistical computation, and Monte Carlo simulation.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

pub mod compute;
pub mod distributions;
pub mod rng;

#[cfg(feature = "stats")]
pub mod stats;
