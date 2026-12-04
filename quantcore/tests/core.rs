//! Integration tests for quanteon-core
//!
//! This module provides comprehensive integration tests for the core crate,
//! covering distributions, RNG, compute, and stats modules.

// Suppress unused dev-dependencies warnings
use approx as _;
use criterion as _;
use libm as _;
use num_complex as _;
use num_traits as _;
use proptest as _;
use rand as _;
use rand_distr as _;
use rayon as _;
use serde as _;
use serde_json as _;
use statrs as _;
use thiserror as _;

#[path = "core_tests/distributions_tests.rs"]
mod distributions_tests;

#[path = "core_tests/rng_tests.rs"]
mod rng_tests;

#[path = "core_tests/compute_tests.rs"]
mod compute_tests;

#[cfg(feature = "stats")]
#[path = "core_tests/stats_tests.rs"]
mod stats_tests;
