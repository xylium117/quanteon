//! Quanteon Core Engine
//!
//! Core quantitative finance engine providing probability distributions,
//! random number generation, statistical computation, and Monte Carlo simulation.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]

// Suppress unused crate dependencies (used via transitive deps)
use libm as _;
use num_traits as _;

// Dev-dependencies used in tests
#[cfg(test)]
use approx as _;
#[cfg(test)]
use criterion as _;
#[cfg(test)]
use proptest as _;
#[cfg(test)]
use rand_distr as _;
#[cfg(test)]
use serde_json as _;
#[cfg(test)]
use statrs as _;
#[cfg(test)]
use thiserror as _;

// Dev-dependencies used in benches
#[cfg(feature = "bench")]
use approx as _;
#[cfg(feature = "bench")]
use criterion as _;
#[cfg(feature = "bench")]
use proptest as _;
#[cfg(feature = "bench")]
use rand_distr as _;
#[cfg(feature = "bench")]
use serde as _;
#[cfg(feature = "bench")]
use serde_json as _;
#[cfg(feature = "bench")]
use statrs as _;
#[cfg(feature = "bench")]
use thiserror as _;

#[cfg(feature = "rayon")]
use rayon as _;

pub mod compute;
pub mod distributions;
pub mod rng;

#[cfg(feature = "stats")]
pub mod stats;
